// 这个模块实现了 Android 平台上 content:// URI 的流式导入。
// 通过 JNI 调用 Kotlin 侧的 ContentUriHelper，将 content:// URI 流式拷贝到
// 应用私有缓存目录，内存开销恒定约 8 KB，无论源文件多大都不会 OOM。
//
// JNI 绑定直接使用 jni-sys 提供的 JNINativeInterface / JNIInvokeInterface 结构体，
// 由编译器保证函数指针偏移正确，彻底杜绝手动索引计数错误。

#[cfg(target_os = "android")]
use ndk_context::android_context;

/// 从 content:// URI 推断文件扩展名。
#[allow(dead_code)]
fn infer_extension(content_uri: &str) -> &'static str {
    let lower = content_uri.to_ascii_lowercase();
    if lower.contains(".cbz") {
        "cbz"
    } else if lower.contains(".zip") {
        "zip"
    } else if lower.contains(".pdf") {
        "pdf"
    } else {
        "bin"
    }
}

#[cfg(target_os = "android")]
pub fn import_from_content_uri(
    app_cache_dir: &std::path::Path,
    uri: &str,
) -> Result<String, String> {
    use std::path::PathBuf;

    let ctx = android_context();
    let vm = ctx.vm() as *mut jni_sys::JavaVM;
    let env = unsafe { jni_bridge::attach_current_thread(vm) }
        .map_err(|e| format!("JNI attach 失败: {}", e))?;

    let ext = infer_extension(uri);
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let file_name = format!("import_{}.{}", timestamp, ext);
    let target_path: PathBuf = app_cache_dir.join("imports").join(&file_name);

    std::fs::create_dir_all(app_cache_dir.join("imports"))
        .map_err(|e| format!("创建导入目录失败: {}", e))?;

    let target_path_str = target_path
        .to_str()
        .ok_or_else(|| "目标路径包含非法字符".to_string())?;

    let jargs = [
        jni_sys::jvalue {
            l: ctx.context() as jni_sys::jobject,
        },
        jni_sys::jvalue {
            l: unsafe { jni_bridge::new_string_utf(env, uri) }
                .map_err(|e| format!("创建 URI 字符串失败: {}", e))?,
        },
        jni_sys::jvalue {
            l: unsafe { jni_bridge::new_string_utf(env, target_path_str) }
                .map_err(|e| format!("创建目标路径字符串失败: {}", e))?,
        },
    ];

    let result = unsafe {
        jni_bridge::call_static_object_method_a(
            env,
            "com/gulugulu/yuhaku/ContentUriHelper",
            "copyContentUri",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            &jargs,
        )
    };

    let local_path = result.map_err(|e| format!("ContentResolver 拷贝失败: {}", e))?;

    let path = std::path::Path::new(&local_path);
    if !path.exists() {
        return Err("导入完成但目标文件不存在".to_string());
    }

    Ok(local_path)
}

#[cfg(not(target_os = "android"))]
pub fn import_from_content_uri(
    _app_cache_dir: &std::path::Path,
    uri: &str,
) -> Result<String, String> {
    Ok(uri.to_string())
}

/// 基于 jni-sys 的最小 JNI 桥接层。
///
/// jni-sys 类型说明（都是指针类型，需要注意多层解引用）：
///   JNIEnv = *const JNINativeInterface_       （指向函数表的指针）
///   JavaVM = *const *const JNIInvokeInterface_ （指向"指向函数表的指针"的指针）
///
/// 解引用方式：
///   env: *mut JNIEnv → *env 得到 JNIEnv → **env 得到 JNINativeInterface_
///   vm:  *mut JavaVM → *vm 得到 JavaVM → **vm 得到 JNIInvokeInterface_
#[cfg(target_os = "android")]
mod jni_bridge {
    use jni_sys::{jobject, jvalue, JNIEnv, JavaVM};
    use std::ffi::{CStr, CString};

    #[derive(Debug)]
    pub struct JniError(pub String);

    impl std::fmt::Display for JniError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    #[inline]
    unsafe fn env_vtable(env: *mut JNIEnv) -> &'static jni_sys::JNINativeInterface_ {
        &*(*env)
    }

    #[inline]
    unsafe fn vm_vtable(vm: *mut JavaVM) -> &'static jni_sys::JNIInvokeInterface_ {
        &*(*vm)
    }

    pub unsafe fn attach_current_thread(vm: *mut JavaVM) -> Result<*mut JNIEnv, JniError> {
        let mut env: *mut JNIEnv = std::ptr::null_mut();
        let vtable = vm_vtable(vm);
        let func = vtable
            .AttachCurrentThread
            .ok_or_else(|| JniError("AttachCurrentThread 函数指针为 null".to_string()))?;
        let rc = func(
            vm,
            &mut env as *mut *mut JNIEnv as *mut *mut std::ffi::c_void,
            std::ptr::null_mut(),
        );
        if rc != 0 || env.is_null() {
            return Err(JniError(format!("AttachCurrentThread 失败, rc={}", rc)));
        }
        Ok(env)
    }

    unsafe fn check_exception(env: *mut JNIEnv) -> Result<(), JniError> {
        let vtable = env_vtable(env);
        let exception = (vtable.ExceptionOccurred.unwrap())(env);
        if exception.is_null() {
            return Ok(());
        }

        (vtable.ExceptionDescribe.unwrap())(env);

        let mut message = String::from("(未知 JNI 异常)");
        let throwable_cls = (vtable.FindClass.unwrap())(
            env,
            b"java/lang/Throwable\0".as_ptr().cast::<std::ffi::c_char>(),
        );
        if !throwable_cls.is_null() {
            let to_string_mid = (vtable.GetMethodID.unwrap())(
                env,
                throwable_cls,
                b"toString\0".as_ptr().cast::<std::ffi::c_char>(),
                b"()Ljava/lang/String;\0"
                    .as_ptr()
                    .cast::<std::ffi::c_char>(),
            );
            if !to_string_mid.is_null() {
                let j_str: jobject = (vtable.CallObjectMethodA.unwrap())(
                    env,
                    exception,
                    to_string_mid,
                    std::ptr::null(),
                );
                if !j_str.is_null() {
                    if let Ok(s) = get_string_utf(env, j_str) {
                        message = s;
                    }
                    (vtable.DeleteLocalRef.unwrap())(env, j_str);
                }
            }
            (vtable.DeleteLocalRef.unwrap())(env, throwable_cls);
        }

        (vtable.ExceptionClear.unwrap())(env);
        Err(JniError(message))
    }

    pub unsafe fn new_string_utf(env: *mut JNIEnv, s: &str) -> Result<jobject, JniError> {
        let c_str = CString::new(s).map_err(|e| JniError(format!("字符串包含 null: {}", e)))?;
        let vtable = env_vtable(env);
        let result = (vtable.NewStringUTF.unwrap())(env, c_str.as_ptr());
        if result.is_null() {
            check_exception(env)?;
            return Err(JniError("NewStringUTF 返回 null".to_string()));
        }
        Ok(result)
    }

    unsafe fn get_string_utf(env: *mut JNIEnv, j_str: jobject) -> Result<String, JniError> {
        let vtable = env_vtable(env);
        let c_str = (vtable.GetStringUTFChars.unwrap())(env, j_str, std::ptr::null_mut());
        if c_str.is_null() {
            return Err(JniError("GetStringUTFChars 返回 null".to_string()));
        }
        let result = CStr::from_ptr(c_str)
            .to_str()
            .map(|s| s.to_string())
            .unwrap_or_default();
        (vtable.ReleaseStringUTFChars.unwrap())(env, j_str, c_str);
        Ok(result)
    }

    fn err_or_exception(env: *mut JNIEnv, fallback: &str) -> JniError {
        match unsafe { check_exception(env) } {
            Ok(()) => JniError(fallback.to_string()),
            Err(e) => e,
        }
    }

    pub unsafe fn call_static_object_method_a(
        env: *mut JNIEnv,
        class_name: &str,
        method_name: &str,
        method_sig: &str,
        args: &[jvalue],
    ) -> Result<String, JniError> {
        let class_cstr =
            CString::new(class_name).map_err(|e| JniError(format!("类名无效: {}", e)))?;
        let method_cstr =
            CString::new(method_name).map_err(|e| JniError(format!("方法名无效: {}", e)))?;
        let sig_cstr =
            CString::new(method_sig).map_err(|e| JniError(format!("签名无效: {}", e)))?;

        let vtable = env_vtable(env);

        let clazz = (vtable.FindClass.unwrap())(env, class_cstr.as_ptr());
        if clazz.is_null() {
            return Err(err_or_exception(env, &format!("找不到类 {}", class_name)));
        }

        let mid = (vtable.GetStaticMethodID.unwrap())(
            env,
            clazz,
            method_cstr.as_ptr(),
            sig_cstr.as_ptr(),
        );
        if mid.is_null() {
            let err = err_or_exception(env, &format!("找不到方法 {}", method_name));
            (vtable.DeleteLocalRef.unwrap())(env, clazz);
            return Err(err);
        }

        let j_result: jobject =
            (vtable.CallStaticObjectMethodA.unwrap())(env, clazz, mid, args.as_ptr());

        (vtable.DeleteLocalRef.unwrap())(env, clazz);

        if j_result.is_null() {
            return Err(err_or_exception(
                env,
                &format!("调用 {} 返回 null", method_name),
            ));
        }

        let result = get_string_utf(env, j_result);
        (vtable.DeleteLocalRef.unwrap())(env, j_result);
        result
    }
}
