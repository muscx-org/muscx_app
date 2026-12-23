#include <android/log.h>
#include <jni.h>
#include <math.h>
#include <mpv/client.h>
#include <stdlib.h>
#include <string.h>

#define LOG_TAG "MuscxMpv"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGW(...) __android_log_print(ANDROID_LOG_WARN, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

/* Provided by libmpv-android-audio-build patch (002.lavc_set_java_vm). */
extern int mpv_lavc_set_java_vm(void *vm);

static mpv_handle *to_mpv(jlong handle) {
    return (mpv_handle *)(uintptr_t)handle;
}

static void set_opt_quiet(mpv_handle *ctx, const char *name, const char *value) {
    int err = mpv_set_option_string(ctx, name, value);
    if (err < 0) {
        LOGW("mpv_set_option_string(%s, %s) failed: %s", name, value, mpv_error_string(err));
    }
}

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *reserved) {
    (void)reserved;
    int rc = mpv_lavc_set_java_vm(vm);
    if (rc < 0) {
        LOGE("mpv_lavc_set_java_vm failed: %d", rc);
    } else {
        LOGI("libmpv JNI initialized (JavaVM registered)");
    }
    return JNI_VERSION_1_6;
}

JNIEXPORT jlong JNICALL
Java_com_muscx_player_NativeMpv_nativeCreate(JNIEnv *env, jclass clazz, jstring ca_file_path) {
    (void)clazz;
    mpv_handle *ctx = mpv_create();
    if (!ctx) {
        LOGE("mpv_create() returned NULL");
        return 0;
    }

    set_opt_quiet(ctx, "vid", "no");
    set_opt_quiet(ctx, "force-window", "no");
    set_opt_quiet(ctx, "idle", "yes");
    set_opt_quiet(ctx, "audio-display", "no");
    set_opt_quiet(ctx, "ao", "audiotrack");
    set_opt_quiet(ctx, "audio-client-name", "muscx");
    set_opt_quiet(ctx, "audio-buffer", "0.2");
    set_opt_quiet(ctx, "gapless-audio", "weak");
    set_opt_quiet(ctx, "prefetch-playlist", "yes");
    set_opt_quiet(ctx, "replaygain", "album");
    set_opt_quiet(ctx, "replaygain-fallback", "0");
    set_opt_quiet(ctx, "replaygain-clip", "no");
    set_opt_quiet(ctx, "cache", "yes");
    set_opt_quiet(ctx, "demuxer-max-bytes", "32MiB");
    set_opt_quiet(ctx, "demuxer-max-back-bytes", "16MiB");
    set_opt_quiet(ctx, "network-timeout", "30");
    set_opt_quiet(ctx, "user-agent", "muscx-android/0.1");

    if (ca_file_path != NULL) {
        const char *ca = (*env)->GetStringUTFChars(env, ca_file_path, NULL);
        if (ca != NULL && ca[0] != '\0') {
            set_opt_quiet(ctx, "tls-verify", "yes");
            set_opt_quiet(ctx, "tls-ca-file", ca);
            LOGI("TLS CA bundle configured: %s", ca);
        } else {
            LOGW("No TLS CA bundle provided; HTTPS streams may fail verification");
        }
        if (ca != NULL) {
            (*env)->ReleaseStringUTFChars(env, ca_file_path, ca);
        }
    }

    int err = mpv_initialize(ctx);
    if (err < 0) {
        LOGE("mpv_initialize() failed: %s", mpv_error_string(err));
        mpv_terminate_destroy(ctx);
        return 0;
    }

    mpv_request_log_messages(ctx, "warn");
    mpv_observe_property(ctx, 1, "time-pos", MPV_FORMAT_DOUBLE);
    mpv_observe_property(ctx, 2, "duration", MPV_FORMAT_DOUBLE);
    mpv_observe_property(ctx, 3, "pause", MPV_FORMAT_FLAG);
    mpv_observe_property(ctx, 4, "paused-for-cache", MPV_FORMAT_FLAG);
    mpv_observe_property(ctx, 5, "core-idle", MPV_FORMAT_FLAG);
    mpv_observe_property(ctx, 6, "playlist-pos", MPV_FORMAT_INT64);

    LOGI("mpv client initialized (api %lu)", mpv_client_api_version());
    return (jlong)(uintptr_t)ctx;
}

JNIEXPORT void JNICALL
Java_com_muscx_player_NativeMpv_nativeDestroy(JNIEnv *env, jclass clazz, jlong handle) {
    (void)env;
    (void)clazz;
    mpv_handle *ctx = to_mpv(handle);
    if (ctx) {
        mpv_terminate_destroy(ctx);
        LOGI("mpv client destroyed");
    }
}

JNIEXPORT void JNICALL
Java_com_muscx_player_NativeMpv_nativeWakeup(JNIEnv *env, jclass clazz, jlong handle) {
    (void)env;
    (void)clazz;
    mpv_handle *ctx = to_mpv(handle);
    if (ctx) {
        mpv_wakeup(ctx);
    }
}

JNIEXPORT jint JNICALL
Java_com_muscx_player_NativeMpv_nativeCommand(JNIEnv *env, jclass clazz, jlong handle, jobjectArray args) {
    (void)clazz;
    mpv_handle *ctx = to_mpv(handle);
    if (!ctx || !args) return MPV_ERROR_INVALID_PARAMETER;

    jsize len = (*env)->GetArrayLength(env, args);
    const char **argv = calloc((size_t)len + 1, sizeof(const char *));
    jstring *jstrs = calloc((size_t)len, sizeof(jstring));
    if (!argv || !jstrs) {
        free(argv);
        free(jstrs);
        return MPV_ERROR_NOMEM;
    }

    for (jsize i = 0; i < len; i++) {
        jstrs[i] = (jstring)(*env)->GetObjectArrayElement(env, args, i);
        argv[i] = jstrs[i] ? (*env)->GetStringUTFChars(env, jstrs[i], NULL) : "";
    }
    argv[len] = NULL;

    int rc = mpv_command(ctx, argv);

    for (jsize i = 0; i < len; i++) {
        if (jstrs[i]) {
            (*env)->ReleaseStringUTFChars(env, jstrs[i], argv[i]);
            (*env)->DeleteLocalRef(env, jstrs[i]);
        }
    }
    free(jstrs);
    free(argv);
    return rc;
}

JNIEXPORT jint JNICALL
Java_com_muscx_player_NativeMpv_nativeSetPropertyString(
    JNIEnv *env, jclass clazz, jlong handle, jstring name, jstring value) {
    (void)clazz;
    mpv_handle *ctx = to_mpv(handle);
    if (!ctx || !name || !value) return MPV_ERROR_INVALID_PARAMETER;
    const char *cname = (*env)->GetStringUTFChars(env, name, NULL);
    const char *cval = (*env)->GetStringUTFChars(env, value, NULL);
    int rc = mpv_set_property_string(ctx, cname, cval);
    (*env)->ReleaseStringUTFChars(env, name, cname);
    (*env)->ReleaseStringUTFChars(env, value, cval);
    return rc;
}

JNIEXPORT jint JNICALL
Java_com_muscx_player_NativeMpv_nativeSetPropertyDouble(
    JNIEnv *env, jclass clazz, jlong handle, jstring name, jdouble value) {
    (void)clazz;
    mpv_handle *ctx = to_mpv(handle);
    if (!ctx || !name) return MPV_ERROR_INVALID_PARAMETER;
    const char *cname = (*env)->GetStringUTFChars(env, name, NULL);
    double v = (double)value;
    int rc = mpv_set_property(ctx, cname, MPV_FORMAT_DOUBLE, &v);
    (*env)->ReleaseStringUTFChars(env, name, cname);
    return rc;
}

JNIEXPORT jint JNICALL
Java_com_muscx_player_NativeMpv_nativeSetPropertyFlag(
    JNIEnv *env, jclass clazz, jlong handle, jstring name, jboolean value) {
    (void)clazz;
    mpv_handle *ctx = to_mpv(handle);
    if (!ctx || !name) return MPV_ERROR_INVALID_PARAMETER;
    const char *cname = (*env)->GetStringUTFChars(env, name, NULL);
    int v = value ? 1 : 0;
    int rc = mpv_set_property(ctx, cname, MPV_FORMAT_FLAG, &v);
    (*env)->ReleaseStringUTFChars(env, name, cname);
    return rc;
}

JNIEXPORT jdouble JNICALL
Java_com_muscx_player_NativeMpv_nativeGetPropertyDouble(
    JNIEnv *env, jclass clazz, jlong handle, jstring name) {
    (void)clazz;
    mpv_handle *ctx = to_mpv(handle);
    if (!ctx || !name) return NAN;
    const char *cname = (*env)->GetStringUTFChars(env, name, NULL);
    double v = NAN;
    int rc = mpv_get_property(ctx, cname, MPV_FORMAT_DOUBLE, &v);
    (*env)->ReleaseStringUTFChars(env, name, cname);
    return rc < 0 ? NAN : v;
}

JNIEXPORT jstring JNICALL
Java_com_muscx_player_NativeMpv_nativeGetPropertyString(
    JNIEnv *env, jclass clazz, jlong handle, jstring name) {
    (void)clazz;
    mpv_handle *ctx = to_mpv(handle);
    if (!ctx || !name) return NULL;
    const char *cname = (*env)->GetStringUTFChars(env, name, NULL);
    char *v = mpv_get_property_string(ctx, cname);
    (*env)->ReleaseStringUTFChars(env, name, cname);
    if (!v) return NULL;
    jstring result = (*env)->NewStringUTF(env, v);
    mpv_free(v);
    return result;
}

JNIEXPORT jstring JNICALL
Java_com_muscx_player_NativeMpv_nativeErrorString(JNIEnv *env, jclass clazz, jint code) {
    (void)clazz;
    const char *msg = mpv_error_string((int)code);
    return (*env)->NewStringUTF(env, msg ? msg : "unknown error");
}

JNIEXPORT void JNICALL
Java_com_muscx_player_NativeMpv_nativeEventLoop(
    JNIEnv *env, jclass clazz, jlong handle, jobject listener) {
    (void)clazz;
    mpv_handle *ctx = to_mpv(handle);
    if (!ctx || !listener) return;

    jclass listener_cls = (*env)->GetObjectClass(env, listener);
    jmethodID on_start_file = (*env)->GetMethodID(env, listener_cls, "onStartFile", "()V");
    jmethodID on_file_loaded = (*env)->GetMethodID(env, listener_cls, "onFileLoaded", "()V");
    jmethodID on_end_file = (*env)->GetMethodID(env, listener_cls, "onEndFile", "(II)V");
    jmethodID on_seek = (*env)->GetMethodID(env, listener_cls, "onSeek", "()V");
    jmethodID on_restart = (*env)->GetMethodID(env, listener_cls, "onPlaybackRestart", "()V");
    jmethodID on_pos = (*env)->GetMethodID(env, listener_cls, "onPositionChanged", "(D)V");
    jmethodID on_dur = (*env)->GetMethodID(env, listener_cls, "onDurationChanged", "(D)V");
    jmethodID on_pause = (*env)->GetMethodID(env, listener_cls, "onPauseChanged", "(Z)V");
    jmethodID on_buf = (*env)->GetMethodID(env, listener_cls, "onBufferingChanged", "(Z)V");
    jmethodID on_idle = (*env)->GetMethodID(env, listener_cls, "onIdleChanged", "(Z)V");
    jmethodID on_pl_pos = (*env)->GetMethodID(env, listener_cls, "onPlaylistPosChanged", "(J)V");

    while (1) {
        mpv_event *ev = mpv_wait_event(ctx, -1.0);
        if (!ev || ev->event_id == MPV_EVENT_NONE) {
            continue;
        }
        if (ev->event_id == MPV_EVENT_SHUTDOWN) {
            break;
        }
        switch (ev->event_id) {
            case MPV_EVENT_START_FILE:
                if (on_start_file) (*env)->CallVoidMethod(env, listener, on_start_file);
                break;
            case MPV_EVENT_FILE_LOADED:
                if (on_file_loaded) (*env)->CallVoidMethod(env, listener, on_file_loaded);
                break;
            case MPV_EVENT_END_FILE: {
                mpv_event_end_file *ef = (mpv_event_end_file *)ev->data;
                if (on_end_file && ef) {
                    (*env)->CallVoidMethod(env, listener, on_end_file, (jint)ef->reason, (jint)ef->error);
                }
                break;
            }
            case MPV_EVENT_SEEK:
                if (on_seek) (*env)->CallVoidMethod(env, listener, on_seek);
                break;
            case MPV_EVENT_PLAYBACK_RESTART:
                if (on_restart) (*env)->CallVoidMethod(env, listener, on_restart);
                break;
            case MPV_EVENT_PROPERTY_CHANGE: {
                mpv_event_property *prop = (mpv_event_property *)ev->data;
                if (!prop || !prop->name || !prop->data) break;
                if (strcmp(prop->name, "time-pos") == 0 && prop->format == MPV_FORMAT_DOUBLE) {
                    if (on_pos) (*env)->CallVoidMethod(env, listener, on_pos, *(double *)prop->data);
                } else if (strcmp(prop->name, "duration") == 0 && prop->format == MPV_FORMAT_DOUBLE) {
                    if (on_dur) (*env)->CallVoidMethod(env, listener, on_dur, *(double *)prop->data);
                } else if (strcmp(prop->name, "pause") == 0 && prop->format == MPV_FORMAT_FLAG) {
                    if (on_pause) (*env)->CallVoidMethod(env, listener, on_pause, (*(int *)prop->data) != 0);
                } else if (strcmp(prop->name, "paused-for-cache") == 0 && prop->format == MPV_FORMAT_FLAG) {
                    if (on_buf) (*env)->CallVoidMethod(env, listener, on_buf, (*(int *)prop->data) != 0);
                } else if (strcmp(prop->name, "core-idle") == 0 && prop->format == MPV_FORMAT_FLAG) {
                    if (on_idle) (*env)->CallVoidMethod(env, listener, on_idle, (*(int *)prop->data) != 0);
                } else if (strcmp(prop->name, "playlist-pos") == 0 && prop->format == MPV_FORMAT_INT64) {
                    if (on_pl_pos) (*env)->CallVoidMethod(env, listener, on_pl_pos, (jlong)(*(int64_t *)prop->data));
                }
                break;
            }
            case MPV_EVENT_LOG_MESSAGE: {
                mpv_event_log_message *msg = (mpv_event_log_message *)ev->data;
                if (msg && msg->text) {
                    if (msg->log_level <= MPV_LOG_LEVEL_ERROR) {
                        LOGE("[%s] %s", msg->prefix ? msg->prefix : "mpv", msg->text);
                    } else if (msg->log_level <= MPV_LOG_LEVEL_WARN) {
                        LOGW("[%s] %s", msg->prefix ? msg->prefix : "mpv", msg->text);
                    } else {
                        LOGI("[%s] %s", msg->prefix ? msg->prefix : "mpv", msg->text);
                    }
                }
                break;
            }
            default:
                break;
        }
        if ((*env)->ExceptionCheck(env)) {
            (*env)->ExceptionDescribe(env);
            (*env)->ExceptionClear(env);
        }
    }
    (*env)->DeleteLocalRef(env, listener_cls);
}
