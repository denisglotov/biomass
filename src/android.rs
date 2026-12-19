use macroquad::miniquad::native::android::{attach_jni_env, ndk_sys, ACTIVITY};
use std::ffi::{CStr, CString};
use std::path::PathBuf;
use std::sync::OnceLock;

const UI_MODE_TYPE_MASK: i32 = 0x0f;
const UI_MODE_TYPE_TELEVISION: i32 = 0x04;

static FILES_DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
static IS_TV_DEVICE: OnceLock<bool> = OnceLock::new();

unsafe fn clear_exception(env: *mut ndk_sys::JNIEnv) -> bool {
    if let Some(check) = (**env).ExceptionCheck {
        if check(env) != 0 {
            if let Some(clear) = (**env).ExceptionClear {
                clear(env);
            }
            return true;
        }
    }
    false
}

unsafe fn delete_local_ref(env: *mut ndk_sys::JNIEnv, obj: ndk_sys::jobject) {
    if !obj.is_null() {
        if let Some(delete) = (**env).DeleteLocalRef {
            delete(env, obj);
        }
    }
}

pub unsafe fn jstring_to_string(
    env: *mut ndk_sys::JNIEnv,
    jstr: ndk_sys::jobject,
) -> Option<String> {
    if env.is_null() || jstr.is_null() {
        return None;
    }
    let get_utf = (**env).GetStringUTFChars?;
    let release_utf = (**env).ReleaseStringUTFChars?;
    let ptr = get_utf(env, jstr as _, std::ptr::null_mut());
    if ptr.is_null() {
        clear_exception(env);
        return None;
    }
    let result = CStr::from_ptr(ptr)
        .to_str()
        .ok()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    release_utf(env, jstr as _, ptr);
    result
}

unsafe fn call_object_method_no_args(
    env: *mut ndk_sys::JNIEnv,
    obj: ndk_sys::jobject,
    method_name: &str,
    sig: &str,
) -> Option<ndk_sys::jobject> {
    if env.is_null() || obj.is_null() {
        return None;
    }
    let get_class = (**env).GetObjectClass?;
    let get_mid = (**env).GetMethodID?;
    let call_obj = (**env).CallObjectMethod?;
    let class = get_class(env, obj);
    if class.is_null() {
        clear_exception(env);
        return None;
    }
    let name_c = CString::new(method_name).ok()?;
    let sig_c = CString::new(sig).ok()?;
    let mid = get_mid(env, class, name_c.as_ptr(), sig_c.as_ptr());
    delete_local_ref(env, class);
    if mid.is_null() {
        clear_exception(env);
        return None;
    }
    let res = call_obj(env, obj, mid);
    if clear_exception(env) || res.is_null() {
        delete_local_ref(env, res);
        return None;
    }
    Some(res)
}

pub fn files_dir() -> Option<PathBuf> {
    FILES_DIR
        .get_or_init(|| unsafe {
            let env = attach_jni_env();
            if env.is_null() || ACTIVITY.is_null() {
                return None;
            }
            let dir_obj =
                call_object_method_no_args(env, ACTIVITY, "getFilesDir", "()Ljava/io/File;")?;
            let path_jstr =
                call_object_method_no_args(env, dir_obj, "getAbsolutePath", "()Ljava/lang/String;");
            delete_local_ref(env, dir_obj);
            let path_jstr = path_jstr?;
            let path = jstring_to_string(env, path_jstr);
            delete_local_ref(env, path_jstr);
            path.map(PathBuf::from)
        })
        .clone()
}

pub fn is_tv_device() -> bool {
    *IS_TV_DEVICE.get_or_init(|| unsafe {
        let env = attach_jni_env();
        if env.is_null() || ACTIVITY.is_null() {
            return false;
        }
        // Check Configuration.uiMode & UI_MODE_TYPE_MASK == UI_MODE_TYPE_TELEVISION
        if let Some(res_obj) = call_object_method_no_args(
            env,
            ACTIVITY,
            "getResources",
            "()Landroid/content/res/Resources;",
        ) {
            let cfg_opt = call_object_method_no_args(
                env,
                res_obj,
                "getConfiguration",
                "()Landroid/content/res/Configuration;",
            );
            delete_local_ref(env, res_obj);
            if let Some(cfg_obj) = cfg_opt {
                if let (Some(get_class), Some(get_fid), Some(get_int)) = (
                    (**env).GetObjectClass,
                    (**env).GetFieldID,
                    (**env).GetIntField,
                ) {
                    let cls = get_class(env, cfg_obj);
                    if !cls.is_null() {
                        let fid =
                            get_fid(env, cls, b"uiMode\0".as_ptr() as _, b"I\0".as_ptr() as _);
                        delete_local_ref(env, cls);
                        if !fid.is_null() {
                            let ui_mode = get_int(env, cfg_obj, fid);
                            if !clear_exception(env)
                                && (ui_mode & UI_MODE_TYPE_MASK) == UI_MODE_TYPE_TELEVISION
                            {
                                delete_local_ref(env, cfg_obj);
                                return true;
                            }
                        } else {
                            clear_exception(env);
                        }
                    }
                }
                delete_local_ref(env, cfg_obj);
            }
        }

        // Fallback: PackageManager.hasSystemFeature("android.software.leanback")
        let Some(pm_obj) = call_object_method_no_args(
            env,
            ACTIVITY,
            "getPackageManager",
            "()Landroid/content/pm/PackageManager;",
        ) else {
            return false;
        };
        let (Some(get_class), Some(get_mid), Some(call_bool), Some(new_str)) = (
            (**env).GetObjectClass,
            (**env).GetMethodID,
            (**env).CallBooleanMethod,
            (**env).NewStringUTF,
        ) else {
            delete_local_ref(env, pm_obj);
            return false;
        };
        let cls = get_class(env, pm_obj);
        if cls.is_null() {
            clear_exception(env);
            delete_local_ref(env, pm_obj);
            return false;
        }
        let mid = get_mid(
            env,
            cls,
            b"hasSystemFeature\0".as_ptr() as _,
            b"(Ljava/lang/String;)Z\0".as_ptr() as _,
        );
        delete_local_ref(env, cls);
        if mid.is_null() {
            clear_exception(env);
            delete_local_ref(env, pm_obj);
            return false;
        }
        let feat = new_str(env, b"android.software.leanback\0".as_ptr() as _);
        if feat.is_null() {
            clear_exception(env);
            delete_local_ref(env, pm_obj);
            return false;
        }
        let has_leanback = call_bool(env, pm_obj, mid, feat) != 0;
        let threw = clear_exception(env);
        delete_local_ref(env, feat);
        delete_local_ref(env, pm_obj);
        !threw && has_leanback
    })
}

pub fn finish_activity() {
    unsafe {
        let env = attach_jni_env();
        if env.is_null() || ACTIVITY.is_null() {
            return;
        }
        let (Some(get_class), Some(get_mid), Some(call_void)) = (
            (**env).GetObjectClass,
            (**env).GetMethodID,
            (**env).CallVoidMethod,
        ) else {
            return;
        };
        let cls = get_class(env, ACTIVITY);
        if cls.is_null() {
            clear_exception(env);
            return;
        }
        let mid = get_mid(env, cls, b"finish\0".as_ptr() as _, b"()V\0".as_ptr() as _);
        delete_local_ref(env, cls);
        if mid.is_null() {
            clear_exception(env);
            return;
        }
        call_void(env, ACTIVITY, mid);
        clear_exception(env);
    }
}
