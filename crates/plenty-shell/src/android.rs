//! Android, through JNI: the Keystore key. Every call is the same Java the Kotlin `ConnectKeys` makes.

use jni::objects::{JByteArray, JObject, JValue};
use jni::{JNIEnv, JavaVM};
use plenty_crypto::signing::DeviceKey;
use plenty_crypto::CryptoError;

/// The phone's Plenty Connect key for one app, in the Android Keystore.
pub struct KeystoreKey {
    vm: JavaVM,
    alias: String,
}

fn fail(e: impl std::fmt::Display) -> CryptoError {
    CryptoError::Signing(format!("the Keystore said no ({e})"))
}

impl KeystoreKey {
    /// The key for `alias` ([crate::key_alias]), reached through the app's Java machine.
    pub fn new(
        app: &android_activity::AndroidApp,
        alias: &str,
    ) -> Result<KeystoreKey, CryptoError> {
        // SAFETY (reviewed, docs/SHELL.md "The Java machine"): android-activity gives the process's JavaVM pointer,
        // valid for the life of the process; JavaVM::from_raw only wraps it, and every use attaches the thread first.
        #[allow(unsafe_code)]
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(fail)?;
        Ok(KeystoreKey {
            vm,
            alias: alias.to_string(),
        })
    }

    /// The key for `alias` from the shell's phone: for when the app's screen isn't open (another Plenty app asking
    /// through the door, a background job), as the Kotlin apps reach their key from any context.
    pub fn for_phone(phone: &crate::phone::Phone, alias: &str) -> Result<KeystoreKey, CryptoError> {
        let vm = phone
            .with("the Keystore couldn't be reached", |env, _| {
                env.get_java_vm()
            })
            .map_err(CryptoError::Signing)?;
        Ok(KeystoreKey {
            vm,
            alias: alias.to_string(),
        })
    }

    fn with_env<T>(
        &self,
        f: impl FnOnce(&mut JNIEnv<'_>) -> jni::errors::Result<T>,
    ) -> Result<T, CryptoError> {
        let mut env = self.vm.attach_current_thread().map_err(fail)?;
        let out = f(&mut env);
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        out.map_err(fail)
    }

    fn store<'a>(env: &mut JNIEnv<'a>) -> jni::errors::Result<JObject<'a>> {
        let name = env.new_string("AndroidKeyStore")?;
        let ks = env
            .call_static_method(
                "java/security/KeyStore",
                "getInstance",
                "(Ljava/lang/String;)Ljava/security/KeyStore;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        env.call_method(
            &ks,
            "load",
            "(Ljava/security/KeyStore$LoadStoreParameter;)V",
            &[JValue::Object(&JObject::null())],
        )?;
        Ok(ks)
    }

    fn has(env: &mut JNIEnv<'_>, ks: &JObject<'_>, alias: &str) -> jni::errors::Result<bool> {
        let a = env.new_string(alias)?;
        env.call_method(
            ks,
            "containsAlias",
            "(Ljava/lang/String;)Z",
            &[JValue::Object(&a)],
        )?
        .z()
    }

    fn make(env: &mut JNIEnv<'_>, alias: &str) -> jni::errors::Result<()> {
        let a = env.new_string(alias)?;
        // KeyProperties.PURPOSE_SIGN = 4
        let builder = env.new_object(
            "android/security/keystore/KeyGenParameterSpec$Builder",
            "(Ljava/lang/String;I)V",
            &[JValue::Object(&a), JValue::Int(4)],
        )?;
        let curve = env.new_string("secp256r1")?;
        let ec = env.new_object(
            "java/security/spec/ECGenParameterSpec",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&curve)],
        )?;
        env.call_method(&builder, "setAlgorithmParameterSpec", "(Ljava/security/spec/AlgorithmParameterSpec;)Landroid/security/keystore/KeyGenParameterSpec$Builder;", &[JValue::Object(&ec)])?;
        let sha = env.new_string("SHA-256")?;
        let digests = env.new_object_array(1, "java/lang/String", &sha)?;
        env.call_method(
            &builder,
            "setDigests",
            "([Ljava/lang/String;)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
            &[JValue::Object(&digests)],
        )?;
        let spec = env
            .call_method(
                &builder,
                "build",
                "()Landroid/security/keystore/KeyGenParameterSpec;",
                &[],
            )?
            .l()?;
        let (ec_name, provider) = (env.new_string("EC")?, env.new_string("AndroidKeyStore")?);
        let gen = env
            .call_static_method(
                "java/security/KeyPairGenerator",
                "getInstance",
                "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/KeyPairGenerator;",
                &[JValue::Object(&ec_name), JValue::Object(&provider)],
            )?
            .l()?;
        env.call_method(
            &gen,
            "initialize",
            "(Ljava/security/spec/AlgorithmParameterSpec;)V",
            &[JValue::Object(&spec)],
        )?;
        env.call_method(&gen, "generateKeyPair", "()Ljava/security/KeyPair;", &[])?;
        Ok(())
    }

    /// The public half (SPKI), making the key pair first if there isn't one.
    pub fn public(&self) -> Result<Vec<u8>, CryptoError> {
        let alias = self.alias.clone();
        self.with_env(|env| {
            let ks = Self::store(env)?;
            if !Self::has(env, &ks, &alias)? {
                Self::make(env, &alias)?;
            }
            let a = env.new_string(&alias)?;
            let cert = env
                .call_method(
                    &ks,
                    "getCertificate",
                    "(Ljava/lang/String;)Ljava/security/cert/Certificate;",
                    &[JValue::Object(&a)],
                )?
                .l()?;
            let key = env
                .call_method(&cert, "getPublicKey", "()Ljava/security/PublicKey;", &[])?
                .l()?;
            let enc: JByteArray = env
                .call_method(&key, "getEncoded", "()[B", &[])?
                .l()?
                .into();
            env.convert_byte_array(enc)
        })
    }

    /// Whether the key is there.
    pub fn exists(&self) -> bool {
        let alias = self.alias.clone();
        self.with_env(|env| {
            let ks = Self::store(env)?;
            Self::has(env, &ks, &alias)
        })
        .unwrap_or(false)
    }
}

impl DeviceKey for KeystoreKey {
    fn public_spki(&self) -> Vec<u8> {
        self.public().unwrap_or_default()
    }

    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let alias = self.alias.clone();
        self.with_env(|env| {
            let ks = Self::store(env)?;
            let a = env.new_string(&alias)?;
            let key = env
                .call_method(
                    &ks,
                    "getKey",
                    "(Ljava/lang/String;[C)Ljava/security/Key;",
                    &[JValue::Object(&a), JValue::Object(&JObject::null())],
                )?
                .l()?;
            let algo = env.new_string("SHA256withECDSA")?;
            let sig = env
                .call_static_method(
                    "java/security/Signature",
                    "getInstance",
                    "(Ljava/lang/String;)Ljava/security/Signature;",
                    &[JValue::Object(&algo)],
                )?
                .l()?;
            env.call_method(
                &sig,
                "initSign",
                "(Ljava/security/PrivateKey;)V",
                &[JValue::Object(&key)],
            )?;
            let data = env.byte_array_from_slice(message)?;
            env.call_method(&sig, "update", "([B)V", &[JValue::Object(&data)])?;
            let out: JByteArray = env.call_method(&sig, "sign", "()[B", &[])?.l()?.into();
            env.convert_byte_array(out)
        })
    }

    fn forget(&self) {
        let alias = self.alias.clone();
        let _ = self.with_env(|env| {
            let ks = Self::store(env)?;
            if Self::has(env, &ks, &alias)? {
                let a = env.new_string(&alias)?;
                env.call_method(
                    &ks,
                    "deleteEntry",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&a)],
                )?;
            }
            Ok(())
        });
    }
}
