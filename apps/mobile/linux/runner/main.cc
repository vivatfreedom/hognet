#include "my_application.h"

#include <malloc.h>

static void configure_allocator_for_media_playback() {
#ifdef M_ARENA_MAX
  // Voice playback uses libmpv through media_kit. Keeping fewer glibc arenas
  // makes short native audio allocations return to the process heap faster.
  mallopt(M_ARENA_MAX, 1);
#endif
#ifdef M_TRIM_THRESHOLD
  mallopt(M_TRIM_THRESHOLD, 64 * 1024);
#endif
}

int main(int argc, char** argv) {
  configure_allocator_for_media_playback();
  g_autoptr(MyApplication) app = my_application_new();
  return g_application_run(G_APPLICATION(app), argc, argv);
}
