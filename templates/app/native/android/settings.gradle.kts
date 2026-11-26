// User-owned host project (created once by `realnative new`).
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories { google(); mavenCentral() }
}
rootProject.name = "__APP_NAME__"
include(":app")
apply(from = "../../generated/android/realnative-settings.gradle.kts")
