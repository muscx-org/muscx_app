plugins {
    kotlin("jvm") version "2.2.21"
    application
}
repositories { mavenCentral() }
dependencies { implementation("net.java.dev.jna:jna:5.16.0") }
kotlin {
    jvmToolchain(17)
    sourceSets.main {
        kotlin.srcDir("../../../../android-native/app/src/main/java/uniffi")
    }
}
application { mainClass.set("SmokeKt") }
tasks.named<JavaExec>("run") {
    systemProperty("jna.library.path", providers.gradleProperty("nativeDir").get())
}
