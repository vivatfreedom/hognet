import java.io.FileInputStream
import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

val keystorePropertiesFile = rootProject.file("key.properties")
val keystoreProperties = Properties()
if (keystorePropertiesFile.exists()) {
    FileInputStream(keystorePropertiesFile).use { keystoreProperties.load(it) }
}

fun releaseSigningValue(name: String): String =
    keystoreProperties.getProperty(name)
        ?: throw GradleException("Missing Android release signing property: $name")

val releaseSigningConfigured = keystorePropertiesFile.exists()

val rustJniLibsDir = layout.buildDirectory.dir("rustJniLibs").get().asFile

android {
    namespace = "net.hognet.app"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        isCoreLibraryDesugaringEnabled = true
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "net.hognet.app"
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        versionCode = flutter.versionCode
        versionName = flutter.versionName
        multiDexEnabled = true
    }

    signingConfigs {
        create("release") {
            if (releaseSigningConfigured) {
                storeFile = rootProject.file(releaseSigningValue("storeFile"))
                storePassword = releaseSigningValue("storePassword")
                keyAlias = releaseSigningValue("keyAlias")
                keyPassword = releaseSigningValue("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = if (releaseSigningConfigured) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDir(rustJniLibsDir)
        }
    }
}

gradle.taskGraph.whenReady {
    val needsReleaseSigning = allTasks.any { task ->
        task.name.contains("Release", ignoreCase = true)
    }
    if (needsReleaseSigning && !releaseSigningConfigured) {
        throw GradleException(
            "Android release signing requires apps/mobile/android/key.properties. " +
                "Create it locally or restore it from GitHub Actions secrets."
        )
    }
}

dependencies {
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:2.1.4")
    implementation("androidx.appcompat:appcompat:1.7.1")
}

val buildRustBridge = tasks.register<Exec>("buildRustBridge") {
    val rustCrateDir = file("../../rust")

    workingDir = rustCrateDir
    environment("ANDROID_NDK_HOME", android.ndkDirectory.absolutePath)
    commandLine(
        "cargo",
        "ndk",
        "-t",
        "x86_64",
        "-t",
        "arm64-v8a",
        "-o",
        rustJniLibsDir.absolutePath,
        "build",
    )

    inputs.dir(rustCrateDir)
    inputs.dir(file("../../../../crates"))
    inputs.file(file("../../../../Cargo.toml"))
    inputs.file(file("../../../../Cargo.lock"))
    outputs.dir(rustJniLibsDir)
}

tasks.named("preBuild") {
    dependsOn(buildRustBridge)
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}
