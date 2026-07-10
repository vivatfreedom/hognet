#include "my_application.h"

#include <flutter_linux/flutter_linux.h>
#include <glib/gstdio.h>
#include <string.h>
#ifdef GDK_WINDOWING_X11
#include <gdk/gdkx.h>
#endif

#include "flutter/generated_plugin_registrant.h"

struct _MyApplication {
  GtkApplication parent_instance;
  char** dart_entrypoint_arguments;
};

G_DEFINE_TYPE(MyApplication, my_application, GTK_TYPE_APPLICATION)

static gint64 file_size(const gchar* path) {
  GStatBuf stat_buf;
  if (g_stat(path, &stat_buf) != 0) {
    return -1;
  }

  return stat_buf.st_size;
}

static gchar* file_mime_type(const gchar* path) {
  gboolean uncertain = FALSE;
  g_autofree gchar* content_type =
      g_content_type_guess(path, nullptr, 0, &uncertain);
  if (content_type == nullptr) {
    return g_strdup("application/octet-stream");
  }

  gchar* mime_type = g_content_type_get_mime_type(content_type);
  if (mime_type == nullptr) {
    return g_strdup("application/octet-stream");
  }

  return mime_type;
}

static void append_clipboard_attachment(FlValue* result,
                                        const gchar* path,
                                        const gchar* file_name,
                                        const gchar* mime_type) {
  FlValue* item = fl_value_new_map();
  fl_value_set_string_take(item, "path", fl_value_new_string(path));
  fl_value_set_string_take(item, "fileName", fl_value_new_string(file_name));
  fl_value_set_string_take(item, "mimeType", fl_value_new_string(mime_type));

  const gint64 size = file_size(path);
  if (size >= 0) {
    fl_value_set_string_take(item, "sizeBytes", fl_value_new_int(size));
  }

  fl_value_append_take(result, item);
}

static void append_file_uri_attachment(FlValue* result, const gchar* uri) {
  g_autoptr(GError) error = nullptr;
  g_autofree gchar* path = g_filename_from_uri(uri, nullptr, &error);
  if (path == nullptr || !g_file_test(path, G_FILE_TEST_IS_REGULAR)) {
    return;
  }

  g_autofree gchar* file_name = g_path_get_basename(path);
  g_autofree gchar* mime_type = file_mime_type(path);
  append_clipboard_attachment(result, path, file_name, mime_type);
}

static gchar* clipboard_image_directory(const gchar* output_directory) {
  if (output_directory != nullptr && output_directory[0] != '\0') {
    return g_build_filename(output_directory, "Clipboard", nullptr);
  }

  return g_build_filename(g_get_user_data_dir(), "hognet", "Clipboard",
                          nullptr);
}

static void append_clipboard_image_attachment(FlValue* result,
                                              GtkClipboard* clipboard,
                                              const gchar* output_directory) {
  g_autoptr(GdkPixbuf) pixbuf = gtk_clipboard_wait_for_image(clipboard);
  if (pixbuf == nullptr) {
    return;
  }

  g_autofree gchar* directory = clipboard_image_directory(output_directory);
  if (g_mkdir_with_parents(directory, 0700) != 0) {
    return;
  }

  const gint64 now_micros = g_get_real_time();
  g_autofree gchar* file_name =
      g_strdup_printf("clipboard-image-%" G_GINT64_FORMAT ".png", now_micros);
  g_autofree gchar* path = g_build_filename(directory, file_name, nullptr);

  g_autoptr(GError) error = nullptr;
  if (!gdk_pixbuf_save(pixbuf, path, "png", &error, nullptr)) {
    return;
  }

  append_clipboard_attachment(result, path, file_name, "image/png");
}

static FlValue* take_clipboard_attachments(const gchar* output_directory) {
  GtkClipboard* clipboard = gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
  FlValue* result = fl_value_new_list();

  g_auto(GStrv) uris = gtk_clipboard_wait_for_uris(clipboard);
  if (uris != nullptr) {
    for (gchar** uri = uris; *uri != nullptr; ++uri) {
      append_file_uri_attachment(result, *uri);
    }
  }

  if (fl_value_get_length(result) == 0 &&
      gtk_clipboard_wait_is_image_available(clipboard)) {
    append_clipboard_image_attachment(result, clipboard, output_directory);
  }

  return result;
}

static const gchar* clipboard_output_directory_from_args(FlValue* args) {
  if (args == nullptr || fl_value_get_type(args) != FL_VALUE_TYPE_MAP) {
    return nullptr;
  }

  FlValue* value = fl_value_lookup_string(args, "outputDirectory");
  if (value == nullptr || fl_value_get_type(value) != FL_VALUE_TYPE_STRING) {
    return nullptr;
  }

  const gchar* output_directory = fl_value_get_string(value);
  if (output_directory == nullptr || output_directory[0] == '\0') {
    return nullptr;
  }

  return output_directory;
}

static void clipboard_method_call_cb(FlMethodChannel* channel,
                                     FlMethodCall* method_call,
                                     gpointer user_data) {
  g_autoptr(FlMethodResponse) response = nullptr;
  const gchar* method = fl_method_call_get_name(method_call);
  if (strcmp(method, "takeClipboardAttachments") == 0) {
    FlValue* args = fl_method_call_get_args(method_call);
    const gchar* output_directory = clipboard_output_directory_from_args(args);
    g_autoptr(FlValue) result = take_clipboard_attachments(output_directory);
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  } else {
    response = FL_METHOD_RESPONSE(fl_method_not_implemented_response_new());
  }

  g_autoptr(GError) error = nullptr;
  if (!fl_method_call_respond(method_call, response, &error)) {
    g_warning("Failed to respond to clipboard method call: %s",
              error->message);
  }
}

static void register_clipboard_attachment_channel(FlView* view) {
  FlBinaryMessenger* messenger =
      fl_engine_get_binary_messenger(fl_view_get_engine(view));
  g_autoptr(FlStandardMethodCodec) codec = fl_standard_method_codec_new();
  FlMethodChannel* channel =
      fl_method_channel_new(messenger, "hognet/clipboard_attachments",
                            FL_METHOD_CODEC(codec));
  fl_method_channel_set_method_call_handler(channel, clipboard_method_call_cb,
                                            nullptr, nullptr);
  g_object_set_data_full(G_OBJECT(view), "hognet-clipboard-channel", channel,
                         g_object_unref);
}

// Called when first Flutter frame received.
static void first_frame_cb(MyApplication* self, FlView* view) {
  gtk_widget_show(gtk_widget_get_toplevel(GTK_WIDGET(view)));
}

// Implements GApplication::activate.
static void my_application_activate(GApplication* application) {
  MyApplication* self = MY_APPLICATION(application);
  GtkWindow* window =
      GTK_WINDOW(gtk_application_window_new(GTK_APPLICATION(application)));

  // Use a header bar when running in GNOME as this is the common style used
  // by applications and is the setup most users will be using (e.g. Ubuntu
  // desktop).
  // If running on X and not using GNOME then just use a traditional title bar
  // in case the window manager does more exotic layout, e.g. tiling.
  // If running on Wayland assume the header bar will work (may need changing
  // if future cases occur).
  gboolean use_header_bar = TRUE;
#ifdef GDK_WINDOWING_X11
  GdkScreen* screen = gtk_window_get_screen(window);
  if (GDK_IS_X11_SCREEN(screen)) {
    const gchar* wm_name = gdk_x11_screen_get_window_manager_name(screen);
    if (g_strcmp0(wm_name, "GNOME Shell") != 0) {
      use_header_bar = FALSE;
    }
  }
#endif
  if (use_header_bar) {
    GtkHeaderBar* header_bar = GTK_HEADER_BAR(gtk_header_bar_new());
    gtk_widget_show(GTK_WIDGET(header_bar));
    gtk_header_bar_set_title(header_bar, "hognet");
    gtk_header_bar_set_show_close_button(header_bar, TRUE);
    gtk_window_set_titlebar(window, GTK_WIDGET(header_bar));
  } else {
    gtk_window_set_title(window, "hognet");
  }

  g_autoptr(GdkPixbuf) window_icon =
      gdk_pixbuf_new_from_file("data/flutter_assets/assets/brand/logo.png",
                               nullptr);
  if (window_icon != nullptr) {
    gtk_window_set_icon(window, window_icon);
  }

  gtk_window_set_default_size(window, 1280, 720);

  g_autoptr(FlDartProject) project = fl_dart_project_new();
  fl_dart_project_set_dart_entrypoint_arguments(
      project, self->dart_entrypoint_arguments);

  FlView* view = fl_view_new(project);
  GdkRGBA background_color;
  // Background defaults to black, override it here if necessary, e.g. #00000000
  // for transparent.
  gdk_rgba_parse(&background_color, "#000000");
  fl_view_set_background_color(view, &background_color);
  gtk_widget_show(GTK_WIDGET(view));
  gtk_container_add(GTK_CONTAINER(window), GTK_WIDGET(view));

  // Show the window when Flutter renders.
  // Requires the view to be realized so we can start rendering.
  g_signal_connect_swapped(view, "first-frame", G_CALLBACK(first_frame_cb),
                           self);
  gtk_widget_realize(GTK_WIDGET(view));

  fl_register_plugins(FL_PLUGIN_REGISTRY(view));
  register_clipboard_attachment_channel(view);

  gtk_widget_grab_focus(GTK_WIDGET(view));
}

// Implements GApplication::local_command_line.
static gboolean my_application_local_command_line(GApplication* application,
                                                  gchar*** arguments,
                                                  int* exit_status) {
  MyApplication* self = MY_APPLICATION(application);
  // Strip out the first argument as it is the binary name.
  self->dart_entrypoint_arguments = g_strdupv(*arguments + 1);

  g_autoptr(GError) error = nullptr;
  if (!g_application_register(application, nullptr, &error)) {
    g_warning("Failed to register: %s", error->message);
    *exit_status = 1;
    return TRUE;
  }

  g_application_activate(application);
  *exit_status = 0;

  return TRUE;
}

// Implements GApplication::startup.
static void my_application_startup(GApplication* application) {
  // MyApplication* self = MY_APPLICATION(object);

  // Perform any actions required at application startup.

  G_APPLICATION_CLASS(my_application_parent_class)->startup(application);
}

// Implements GApplication::shutdown.
static void my_application_shutdown(GApplication* application) {
  // MyApplication* self = MY_APPLICATION(object);

  // Perform any actions required at application shutdown.

  G_APPLICATION_CLASS(my_application_parent_class)->shutdown(application);
}

// Implements GObject::dispose.
static void my_application_dispose(GObject* object) {
  MyApplication* self = MY_APPLICATION(object);
  g_clear_pointer(&self->dart_entrypoint_arguments, g_strfreev);
  G_OBJECT_CLASS(my_application_parent_class)->dispose(object);
}

static void my_application_class_init(MyApplicationClass* klass) {
  G_APPLICATION_CLASS(klass)->activate = my_application_activate;
  G_APPLICATION_CLASS(klass)->local_command_line =
      my_application_local_command_line;
  G_APPLICATION_CLASS(klass)->startup = my_application_startup;
  G_APPLICATION_CLASS(klass)->shutdown = my_application_shutdown;
  G_OBJECT_CLASS(klass)->dispose = my_application_dispose;
}

static void my_application_init(MyApplication* self) {}

MyApplication* my_application_new() {
  // Set the program name to the application ID, which helps various systems
  // like GTK and desktop environments map this running application to its
  // corresponding .desktop file. This ensures better integration by allowing
  // the application to be recognized beyond its binary name.
  g_set_prgname(APPLICATION_ID);

  return MY_APPLICATION(g_object_new(my_application_get_type(),
                                     "application-id", APPLICATION_ID, "flags",
                                     G_APPLICATION_NON_UNIQUE, nullptr));
}
