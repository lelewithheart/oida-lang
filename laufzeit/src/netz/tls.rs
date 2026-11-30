//! Verschlüsselte Verbindungen für den Wirt: HTTPS und `wss://`.
//!
//! Der Wirt zeigt den Gästen ein Zertifikat und verschlüsselt alles, was über die Leitung geht
//! (TLS ab 1.2). Die Arbeit macht, was das System mitbringt:
//!
//! - unter Windows SChannel (`secur32.dll`), das Zertifikat liest `crypt32.dll`;
//! - sonst die OpenSSL-Bibliothek des Systems (`libssl`), wie beim Holen mit HTTPS.
//!
//! Beides wird erst geladen, wenn ein Programm wirklich einen sicheren Wirt aufmacht.
//!
//! Nach außen ist beides dasselbe: eine [`Einstellung`] (Zertifikat und Schlüssel aus einer
//! `.pfx`- oder `.p12`-Datei) und ein [`TlsStrom`], von dem ein Thread lesen kann, während ein
//! anderer schreibt (das braucht ein Sockn). Der Handschlag geschieht beim ersten Lesen oder
//! Schreiben: So hält ein Gast, der sich dabei Zeit lässt, den Türsteher nicht auf.

pub(super) use bau::{Einstellung, TlsStrom};

// --------------------------------------------------------------- OpenSSL

#[cfg(not(windows))]
mod bau {
    use std::ffi::{CString, c_char, c_int, c_long, c_short, c_ulong, c_void};
    use std::io;
    use std::net::{Shutdown, SocketAddr, TcpStream};
    use std::os::fd::AsRawFd;
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
    use std::time::Duration;

    unsafe extern "C" {
        fn dlopen(name: *const c_char, art: c_int) -> *mut c_void;
        fn dlsym(bibliothek: *mut c_void, name: *const c_char) -> *mut c_void;
        fn poll(wer: *mut Frage, anzahl: Anzahl, millisekunden: c_int) -> c_int;
    }
    const RTLD_NOW: c_int = 2;

    #[cfg(target_os = "macos")]
    type Anzahl = std::ffi::c_uint;
    #[cfg(not(target_os = "macos"))]
    type Anzahl = c_ulong;

    /// `struct pollfd`: auf welche Verbindung gewartet wird, und worauf.
    #[repr(C)]
    struct Frage {
        fd: c_int,
        worauf: c_short,
        geschehen: c_short,
    }
    const POLLIN: c_short = 1;
    const POLLOUT: c_short = 4;

    /// Die Funktionen aus libssl und libcrypto (die Angaben stehen in openssl/ssl.h und pkcs12.h).
    struct Openssl {
        tls_server_method: unsafe extern "C" fn() -> *const c_void,
        ctx_new: unsafe extern "C" fn(*const c_void) -> *mut c_void,
        ctx_free: unsafe extern "C" fn(*mut c_void),
        ctx_ctrl: unsafe extern "C" fn(*mut c_void, c_int, c_long, *mut c_void) -> c_long,
        ctx_use_certificate: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
        ctx_use_private_key: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
        ctx_check_private_key: unsafe extern "C" fn(*const c_void) -> c_int,
        new: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
        free: unsafe extern "C" fn(*mut c_void),
        set_fd: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
        set_accept_state: unsafe extern "C" fn(*mut c_void),
        read: unsafe extern "C" fn(*mut c_void, *mut c_void, c_int) -> c_int,
        write: unsafe extern "C" fn(*mut c_void, *const c_void, c_int) -> c_int,
        get_error: unsafe extern "C" fn(*const c_void, c_int) -> c_int,
        shutdown: unsafe extern "C" fn(*mut c_void) -> c_int,
        d2i_pkcs12: unsafe extern "C" fn(*mut *mut c_void, *mut *const u8, c_long) -> *mut c_void,
        pkcs12_parse: unsafe extern "C" fn(*mut c_void, *const c_char, *mut *mut c_void, *mut *mut c_void, *mut *mut c_void) -> c_int,
        pkcs12_free: unsafe extern "C" fn(*mut c_void),
        x509_free: unsafe extern "C" fn(*mut c_void),
        pkey_free: unsafe extern "C" fn(*mut c_void),
        sk_num: unsafe extern "C" fn(*const c_void) -> c_int,
        sk_value: unsafe extern "C" fn(*const c_void, c_int) -> *mut c_void,
        sk_free: unsafe extern "C" fn(*mut c_void),
        err_clear_error: unsafe extern "C" fn(),
    }

    unsafe impl Sync for Openssl {}
    unsafe impl Send for Openssl {}

    const SSL_CTRL_EXTRA_CHAIN_CERT: c_int = 14;
    const SSL_CTRL_SET_MIN_PROTO_VERSION: c_int = 123;
    const TLS1_2_VERSION: c_long = 0x0303;
    const SSL_ERROR_WANT_READ: c_int = 2;
    const SSL_ERROR_WANT_WRITE: c_int = 3;
    const SSL_ERROR_SYSCALL: c_int = 5;
    const SSL_ERROR_ZERO_RETURN: c_int = 6;

    fn openssl() -> Result<&'static Openssl, String> {
        static GELADEN: OnceLock<Option<Openssl>> = OnceLock::new();
        GELADEN
            .get_or_init(|| unsafe {
                let lade = |namen: &[&str]| {
                    namen.iter().map(|name| dlopen(CString::new(*name).unwrap().as_ptr(), RTLD_NOW)).find(|b| !b.is_null())
                };
                let ssl = lade(&["libssl.so.3", "libssl.so.1.1", "libssl.so", "libssl.3.dylib", "libssl.dylib", "/opt/homebrew/opt/openssl@3/lib/libssl.3.dylib", "/usr/local/opt/openssl@3/lib/libssl.3.dylib"])?;
                let crypto = lade(&["libcrypto.so.3", "libcrypto.so.1.1", "libcrypto.so", "libcrypto.3.dylib", "libcrypto.dylib", "/opt/homebrew/opt/openssl@3/lib/libcrypto.3.dylib", "/usr/local/opt/openssl@3/lib/libcrypto.3.dylib"])?;
                let namen = [
                    (ssl, "TLS_server_method"),
                    (ssl, "SSL_CTX_new"),
                    (ssl, "SSL_CTX_free"),
                    (ssl, "SSL_CTX_ctrl"),
                    (ssl, "SSL_CTX_use_certificate"),
                    (ssl, "SSL_CTX_use_PrivateKey"),
                    (ssl, "SSL_CTX_check_private_key"),
                    (ssl, "SSL_new"),
                    (ssl, "SSL_free"),
                    (ssl, "SSL_set_fd"),
                    (ssl, "SSL_set_accept_state"),
                    (ssl, "SSL_read"),
                    (ssl, "SSL_write"),
                    (ssl, "SSL_get_error"),
                    (ssl, "SSL_shutdown"),
                    (crypto, "d2i_PKCS12"),
                    (crypto, "PKCS12_parse"),
                    (crypto, "PKCS12_free"),
                    (crypto, "X509_free"),
                    (crypto, "EVP_PKEY_free"),
                    (crypto, "OPENSSL_sk_num"),
                    (crypto, "OPENSSL_sk_value"),
                    (crypto, "OPENSSL_sk_free"),
                    (crypto, "ERR_clear_error"),
                ];
                let z: Vec<*mut c_void> =
                    namen.iter().map(|(bibliothek, name)| dlsym(*bibliothek, CString::new(*name).unwrap().as_ptr())).collect();
                // Erst wenn alle da sind, werden aus den Zeigern Funktionen.
                if z.iter().any(|zeiger| zeiger.is_null()) {
                    return None;
                }
                Some(Openssl {
                    tls_server_method: std::mem::transmute(z[0]),
                    ctx_new: std::mem::transmute(z[1]),
                    ctx_free: std::mem::transmute(z[2]),
                    ctx_ctrl: std::mem::transmute(z[3]),
                    ctx_use_certificate: std::mem::transmute(z[4]),
                    ctx_use_private_key: std::mem::transmute(z[5]),
                    ctx_check_private_key: std::mem::transmute(z[6]),
                    new: std::mem::transmute(z[7]),
                    free: std::mem::transmute(z[8]),
                    set_fd: std::mem::transmute(z[9]),
                    set_accept_state: std::mem::transmute(z[10]),
                    read: std::mem::transmute(z[11]),
                    write: std::mem::transmute(z[12]),
                    get_error: std::mem::transmute(z[13]),
                    shutdown: std::mem::transmute(z[14]),
                    d2i_pkcs12: std::mem::transmute(z[15]),
                    pkcs12_parse: std::mem::transmute(z[16]),
                    pkcs12_free: std::mem::transmute(z[17]),
                    x509_free: std::mem::transmute(z[18]),
                    pkey_free: std::mem::transmute(z[19]),
                    sk_num: std::mem::transmute(z[20]),
                    sk_value: std::mem::transmute(z[21]),
                    sk_free: std::mem::transmute(z[22]),
                    err_clear_error: std::mem::transmute(z[23]),
                })
            })
            .as_ref()
            .ok_or_else(|| "Fia an sichan Wirt brauch i OpenSSL (libssl), und des find i do ned.".to_string())
    }

    fn sperre<T>(schloss: &Mutex<T>) -> MutexGuard<'_, T> {
        schloss.lock().unwrap_or_else(|vergiftet| vergiftet.into_inner())
    }

    /// Zertifikat und Schlüssel, fertig für neue Verbindungen (ein `SSL_CTX`).
    pub struct Einstellung {
        ctx: *mut c_void,
    }

    // Ein SSL_CTX darf von mehreren Threads zugleich verwendet werden.
    unsafe impl Sync for Einstellung {}
    unsafe impl Send for Einstellung {}

    impl Drop for Einstellung {
        fn drop(&mut self) {
            if let Ok(o) = openssl() {
                unsafe { (o.ctx_free)(self.ctx) };
            }
        }
    }

    impl Einstellung {
        /// Liest Zertifikat und Schlüssel aus einer `.pfx`- oder `.p12`-Datei.
        pub fn laden(datei: &str, passwort: &str) -> Result<Arc<Einstellung>, String> {
            let roh = std::fs::read(datei).map_err(|_| format!("Des Zertifikat {datei} find i ned oda kaun's ned lesn."))?;
            let o = openssl()?;
            let passwort = CString::new(passwort).map_err(|_| "Im Passwort derf ka Null-Zeichn sei.".to_string())?;
            unsafe {
                let mut anfang = roh.as_ptr();
                let p12 = (o.d2i_pkcs12)(std::ptr::null_mut(), &mut anfang, roh.len() as c_long);
                if p12.is_null() {
                    (o.err_clear_error)();
                    return Err(format!("{datei} is ka Zertifikat mit Schlüssl (.pfx oda .p12)."));
                }
                let (mut schluessel, mut zertifikat, mut kette) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                let gelesen = (o.pkcs12_parse)(p12, passwort.as_ptr(), &mut schluessel, &mut zertifikat, &mut kette);
                (o.pkcs12_free)(p12);
                if gelesen != 1 {
                    (o.err_clear_error)();
                    return Err(format!("Des Passwort passt ned zu {datei} (oda de Datei is ned zum Lesn)."));
                }
                let ctx = (o.ctx_new)((o.tls_server_method)());
                let mut passt = !ctx.is_null() && !schluessel.is_null() && !zertifikat.is_null();
                if passt {
                    (o.ctx_ctrl)(ctx, SSL_CTRL_SET_MIN_PROTO_VERSION, TLS1_2_VERSION, std::ptr::null_mut());
                    passt = (o.ctx_use_certificate)(ctx, zertifikat) == 1
                        && (o.ctx_use_private_key)(ctx, schluessel) == 1
                        && (o.ctx_check_private_key)(ctx) == 1;
                }
                // Was zwischen dem Zertifikat und einer bekannten Stelle liegt, wird mitgeschickt.
                // (Ein Zertifikat, das die Einstellung übernimmt, gehört ab dann ihr.)
                if !kette.is_null() {
                    for i in 0..(o.sk_num)(kette) {
                        let glied = (o.sk_value)(kette, i);
                        if !passt || (o.ctx_ctrl)(ctx, SSL_CTRL_EXTRA_CHAIN_CERT, 0, glied) != 1 {
                            (o.x509_free)(glied);
                        }
                    }
                    (o.sk_free)(kette);
                }
                if !zertifikat.is_null() {
                    (o.x509_free)(zertifikat);
                }
                if !schluessel.is_null() {
                    (o.pkey_free)(schluessel);
                }
                if !passt {
                    if !ctx.is_null() {
                        (o.ctx_free)(ctx);
                    }
                    (o.err_clear_error)();
                    return Err(format!("In {datei} is ka Zertifikat mit an Schlüssl drin, der dazua passt."));
                }
                Ok(Arc::new(Einstellung { ctx }))
            }
        }

        /// Am Ende des Programms: Hier bleibt nichts liegen.
        pub fn aufraeumen(&self) {}
    }

    struct Ssl(*mut c_void);
    unsafe impl Send for Ssl {}

    /// Eine verschlüsselte Verbindung zu einem Gast.
    ///
    /// Die Verbindung darunter wartet nie von selbst: Kann OpenSSL gerade nicht weiter, sagt es,
    /// worauf es wartet, und gewartet wird hier draußen, ohne das Schloss zu halten. So kann ein
    /// Thread auf die nächste Nachricht warten, während ein anderer schreibt.
    pub struct TlsStrom {
        tcp: TcpStream,
        ssl: Mutex<Ssl>,
        /// Immer nur einer schreibt, von Anfang bis Ende.
        schreiben: Mutex<()>,
        /// Wie lange gewartet wird, in Millisekunden (-1: ohne Ende).
        lese_zeit: AtomicI64,
        schreib_zeit: AtomicI64,
        _einstellung: Arc<Einstellung>,
    }

    fn millisekunden(zeit: Option<Duration>) -> i64 {
        zeit.map_or(-1, |z| z.as_millis().clamp(1, i32::MAX as u128) as i64)
    }

    impl TlsStrom {
        pub fn neu(tcp: TcpStream, einstellung: Arc<Einstellung>, wartezeit: Option<Duration>) -> io::Result<TlsStrom> {
            let o = openssl().map_err(io::Error::other)?;
            tcp.set_nonblocking(true)?;
            let ssl = unsafe {
                let ssl = (o.new)(einstellung.ctx);
                if ssl.is_null() || (o.set_fd)(ssl, tcp.as_raw_fd()) != 1 {
                    if !ssl.is_null() {
                        (o.free)(ssl);
                    }
                    return Err(io::Error::other("SSL_new"));
                }
                (o.set_accept_state)(ssl);
                ssl
            };
            Ok(TlsStrom {
                tcp,
                ssl: Mutex::new(Ssl(ssl)),
                schreiben: Mutex::new(()),
                lese_zeit: AtomicI64::new(millisekunden(wartezeit)),
                schreib_zeit: AtomicI64::new(millisekunden(wartezeit)),
                _einstellung: einstellung,
            })
        }

        /// Wartet, bis die Verbindung etwas zu lesen hat (oder etwas annimmt).
        fn warte(&self, lesen: bool) -> io::Result<()> {
            let zeit = if lesen { &self.lese_zeit } else { &self.schreib_zeit }.load(Ordering::Relaxed);
            let mut frage = Frage { fd: self.tcp.as_raw_fd(), worauf: if lesen { POLLIN } else { POLLOUT }, geschehen: 0 };
            loop {
                match unsafe { poll(&mut frage, 1, zeit as c_int) } {
                    0 => return Err(io::Error::from(io::ErrorKind::TimedOut)),
                    anzahl if anzahl > 0 => return Ok(()),
                    _ => {
                        let fehler = io::Error::last_os_error();
                        if fehler.kind() != io::ErrorKind::Interrupted {
                            return Err(fehler);
                        }
                    }
                }
            }
        }

        pub fn lesen(&self, ziel: &mut [u8]) -> io::Result<usize> {
            if ziel.is_empty() {
                return Ok(0);
            }
            let o = openssl().map_err(io::Error::other)?;
            loop {
                let fehler = unsafe {
                    let ssl = sperre(&self.ssl);
                    (o.err_clear_error)();
                    let anzahl = (o.read)(ssl.0, ziel.as_mut_ptr() as *mut c_void, ziel.len().min(c_int::MAX as usize) as c_int);
                    if anzahl > 0 {
                        return Ok(anzahl as usize);
                    }
                    (o.get_error)(ssl.0, anzahl)
                };
                match fehler {
                    SSL_ERROR_WANT_READ => self.warte(true)?,
                    SSL_ERROR_WANT_WRITE => self.warte(false)?,
                    // Der Gast hat sich verabschiedet oder einfach zugemacht.
                    SSL_ERROR_ZERO_RETURN | SSL_ERROR_SYSCALL => return Ok(0),
                    _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "TLS")),
                }
            }
        }

        pub fn schreiben(&self, daten: &[u8]) -> io::Result<()> {
            let o = openssl().map_err(io::Error::other)?;
            let _einer = sperre(&self.schreiben);
            let mut fertig = 0;
            while fertig < daten.len() {
                let stueck = &daten[fertig..];
                let fehler = unsafe {
                    let ssl = sperre(&self.ssl);
                    (o.err_clear_error)();
                    let anzahl = (o.write)(ssl.0, stueck.as_ptr() as *const c_void, stueck.len().min(c_int::MAX as usize) as c_int);
                    if anzahl > 0 {
                        fertig += anzahl as usize;
                        continue;
                    }
                    (o.get_error)(ssl.0, anzahl)
                };
                match fehler {
                    SSL_ERROR_WANT_READ => self.warte(true)?,
                    SSL_ERROR_WANT_WRITE => self.warte(false)?,
                    _ => return Err(io::Error::from(io::ErrorKind::BrokenPipe)),
                }
            }
            Ok(())
        }

        pub fn wartezeit_lesen(&self, zeit: Option<Duration>) {
            self.lese_zeit.store(millisekunden(zeit), Ordering::Relaxed);
        }

        /// Verabschiedet sich (beim Zumachen der eigenen Richtung) und macht die Verbindung zu.
        pub fn zumachen(&self, wie: Shutdown) {
            if !matches!(wie, Shutdown::Read) {
                if let Ok(o) = openssl() {
                    let ssl = sperre(&self.ssl);
                    unsafe {
                        (o.err_clear_error)();
                        (o.shutdown)(ssl.0);
                    }
                }
            }
            let _ = self.tcp.shutdown(wie);
        }

        pub fn gegenueber(&self) -> io::Result<SocketAddr> {
            self.tcp.peer_addr()
        }
    }

    impl Drop for TlsStrom {
        fn drop(&mut self) {
            if let Ok(o) = openssl() {
                unsafe { (o.free)(sperre(&self.ssl).0) };
            }
        }
    }
}

// -------------------------------------------------------------- SChannel

#[cfg(windows)]
mod bau {
    use std::ffi::c_void;
    use std::io::{self, Read, Write};
    use std::net::{Shutdown, SocketAddr, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
    use std::time::Duration;

    type Griff = *mut c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> Griff;
        fn GetProcAddress(bibliothek: Griff, name: *const u8) -> Griff;
        fn GetLastError() -> u32;
        fn GetCurrentProcessId() -> u32;
        fn OpenProcess(zugriff: u32, erben: i32, nummer: u32) -> Griff;
        fn GetExitCodeProcess(prozess: Griff, code: *mut u32) -> i32;
        fn CloseHandle(griff: Griff) -> i32;
        fn SetConsoleCtrlHandler(funktion: Option<unsafe extern "system" fn(u32) -> i32>, dazu: i32) -> i32;
    }

    // Die Strukturen stehen in sspi.h, schannel.h und wincrypt.h.

    /// `SecHandle`: ein Griff von SSPI (für die Anmeldung und für eine Verbindung).
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct SecHandle {
        unten: usize,
        oben: usize,
    }

    /// `SecBuffer`
    #[repr(C)]
    struct Puffer {
        groesse: u32,
        art: u32,
        daten: *mut c_void,
    }

    /// `SecBufferDesc`
    #[repr(C)]
    struct Pufferliste {
        version: u32,
        anzahl: u32,
        puffer: *mut Puffer,
    }

    /// `SCHANNEL_CRED`
    #[repr(C)]
    struct Anmeldung {
        version: u32,
        zertifikate: u32,
        zertifikat: *const Griff,
        wurzeln: Griff,
        mapper: u32,
        mapper_liste: *mut c_void,
        verfahren: u32,
        verfahren_liste: *mut u32,
        protokolle: u32,
        mindest_staerke: u32,
        hoechst_staerke: u32,
        lebensdauer: u32,
        schalter: u32,
        format: u32,
    }

    /// `SecPkgContext_StreamSizes`
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Groessen {
        kopf: u32,
        schluss: u32,
        hoechstens: u32,
        puffer: u32,
        block: u32,
    }

    /// `CRYPT_DATA_BLOB`
    #[repr(C)]
    struct Klumpen {
        groesse: u32,
        daten: *const u8,
    }

    /// `CRYPT_KEY_PROV_INFO`: wo Windows den Schlüssel zu einem Zertifikat abgelegt hat.
    #[repr(C)]
    struct SchluesselOrt {
        behaelter: *const u16,
        anbieter: *const u16,
        art: u32,
        schalter: u32,
        angaben: u32,
        angaben_liste: *mut c_void,
        zweck: u32,
    }

    const SECBUFFER_EMPTY: u32 = 0;
    const SECBUFFER_DATA: u32 = 1;
    const SECBUFFER_TOKEN: u32 = 2;
    const SECBUFFER_EXTRA: u32 = 5;
    const SECBUFFER_STREAM_TRAILER: u32 = 6;
    const SECBUFFER_STREAM_HEADER: u32 = 7;
    const SECPKG_CRED_INBOUND: u32 = 1;
    const SECPKG_ATTR_STREAM_SIZES: u32 = 4;
    const SCHANNEL_CRED_VERSION: u32 = 4;
    const SCHANNEL_SHUTDOWN: u32 = 1;
    const SCH_USE_STRONG_CRYPTO: u32 = 0x0040_0000;
    /// ASC_REQ_REPLAY_DETECT | SEQUENCE_DETECT | CONFIDENTIALITY | ALLOCATE_MEMORY | EXTENDED_ERROR | STREAM
    const WUENSCHE: u32 = 0x4 | 0x8 | 0x10 | 0x100 | 0x8000 | 0x1_0000;
    const SEC_E_OK: i32 = 0;
    const SEC_I_CONTINUE_NEEDED: i32 = 0x0009_0312;
    const SEC_I_CONTEXT_EXPIRED: i32 = 0x0009_0317;
    const SEC_E_INCOMPLETE_MESSAGE: i32 = 0x8009_0318_u32 as i32;
    const CERT_KEY_PROV_INFO_PROP_ID: u32 = 2;
    const CRYPT_DELETEKEYSET: u32 = 0x10;
    const CRYPT_MACHINE_KEYSET: u32 = 0x20;
    const ERROR_INVALID_PASSWORD: u32 = 86;

    /// Die Funktionen aus secur32.dll, crypt32.dll, advapi32.dll und ncrypt.dll.
    struct Windows {
        acquire_credentials: unsafe extern "system" fn(
            *const u16,
            *const u16,
            u32,
            *mut c_void,
            *mut c_void,
            *mut c_void,
            *mut c_void,
            *mut SecHandle,
            *mut i64,
        ) -> i32,
        free_credentials: unsafe extern "system" fn(*mut SecHandle) -> i32,
        accept: unsafe extern "system" fn(
            *mut SecHandle,
            *mut SecHandle,
            *mut Pufferliste,
            u32,
            u32,
            *mut SecHandle,
            *mut Pufferliste,
            *mut u32,
            *mut i64,
        ) -> i32,
        delete_context: unsafe extern "system" fn(*mut SecHandle) -> i32,
        apply_control_token: unsafe extern "system" fn(*mut SecHandle, *mut Pufferliste) -> i32,
        query_attributes: unsafe extern "system" fn(*mut SecHandle, u32, *mut c_void) -> i32,
        encrypt: unsafe extern "system" fn(*mut SecHandle, u32, *mut Pufferliste, u32) -> i32,
        decrypt: unsafe extern "system" fn(*mut SecHandle, *mut Pufferliste, u32, *mut u32) -> i32,
        free_context_buffer: unsafe extern "system" fn(*mut c_void) -> i32,
        pfx_import: unsafe extern "system" fn(*const Klumpen, *const u16, u32) -> Griff,
        cert_enum: unsafe extern "system" fn(Griff, Griff) -> Griff,
        cert_property: unsafe extern "system" fn(Griff, u32, *mut c_void, *mut u32) -> i32,
        cert_free: unsafe extern "system" fn(Griff) -> i32,
        cert_close_store: unsafe extern "system" fn(Griff, u32) -> i32,
        crypt_acquire_context: unsafe extern "system" fn(*mut usize, *const u16, *const u16, u32, u32) -> i32,
        ncrypt_open_provider: unsafe extern "system" fn(*mut usize, *const u16, u32) -> i32,
        ncrypt_open_key: unsafe extern "system" fn(usize, *mut usize, *const u16, u32, u32) -> i32,
        ncrypt_delete_key: unsafe extern "system" fn(usize, u32) -> i32,
        ncrypt_free: unsafe extern "system" fn(usize) -> i32,
    }

    // Die Zeiger zeigen auf Code in DLLs, die bis zum Ende des Programms geladen bleiben.
    unsafe impl Sync for Windows {}
    unsafe impl Send for Windows {}

    fn breit(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn windows() -> Result<&'static Windows, String> {
        static GELADEN: OnceLock<Option<Windows>> = OnceLock::new();
        GELADEN
            .get_or_init(|| unsafe {
                let namen = [
                    ("secur32.dll", "AcquireCredentialsHandleW"),
                    ("secur32.dll", "FreeCredentialsHandle"),
                    ("secur32.dll", "AcceptSecurityContext"),
                    ("secur32.dll", "DeleteSecurityContext"),
                    ("secur32.dll", "ApplyControlToken"),
                    ("secur32.dll", "QueryContextAttributesW"),
                    ("secur32.dll", "EncryptMessage"),
                    ("secur32.dll", "DecryptMessage"),
                    ("secur32.dll", "FreeContextBuffer"),
                    ("crypt32.dll", "PFXImportCertStore"),
                    ("crypt32.dll", "CertEnumCertificatesInStore"),
                    ("crypt32.dll", "CertGetCertificateContextProperty"),
                    ("crypt32.dll", "CertFreeCertificateContext"),
                    ("crypt32.dll", "CertCloseStore"),
                    ("advapi32.dll", "CryptAcquireContextW"),
                    ("ncrypt.dll", "NCryptOpenStorageProvider"),
                    ("ncrypt.dll", "NCryptOpenKey"),
                    ("ncrypt.dll", "NCryptDeleteKey"),
                    ("ncrypt.dll", "NCryptFreeObject"),
                ];
                let z: Vec<Griff> = namen
                    .iter()
                    .map(|(dll, name)| {
                        let dll = LoadLibraryW(breit(dll).as_ptr());
                        if dll.is_null() { std::ptr::null_mut() } else { GetProcAddress(dll, format!("{name}\0").as_ptr()) }
                    })
                    .collect();
                // Erst wenn alle da sind, werden aus den Zeigern Funktionen.
                if z.iter().any(|zeiger| zeiger.is_null()) {
                    return None;
                }
                Some(Windows {
                    acquire_credentials: std::mem::transmute(z[0]),
                    free_credentials: std::mem::transmute(z[1]),
                    accept: std::mem::transmute(z[2]),
                    delete_context: std::mem::transmute(z[3]),
                    apply_control_token: std::mem::transmute(z[4]),
                    query_attributes: std::mem::transmute(z[5]),
                    encrypt: std::mem::transmute(z[6]),
                    decrypt: std::mem::transmute(z[7]),
                    free_context_buffer: std::mem::transmute(z[8]),
                    pfx_import: std::mem::transmute(z[9]),
                    cert_enum: std::mem::transmute(z[10]),
                    cert_property: std::mem::transmute(z[11]),
                    cert_free: std::mem::transmute(z[12]),
                    cert_close_store: std::mem::transmute(z[13]),
                    crypt_acquire_context: std::mem::transmute(z[14]),
                    ncrypt_open_provider: std::mem::transmute(z[15]),
                    ncrypt_open_key: std::mem::transmute(z[16]),
                    ncrypt_delete_key: std::mem::transmute(z[17]),
                    ncrypt_free: std::mem::transmute(z[18]),
                })
            })
            .as_ref()
            .ok_or_else(|| "Windows gibt ma de Vaschlüsslung ned her (secur32.dll oda crypt32.dll).".to_string())
    }

    fn sperre<T>(schloss: &Mutex<T>) -> MutexGuard<'_, T> {
        schloss.lock().unwrap_or_else(|vergiftet| vergiftet.into_inner())
    }

    // ------------------------------------------------ abgelegte Schlüssel wieder loswerden
    //
    // Ein Programm, das mittendrin abgeschossen wird, kommt nicht mehr zum Aufräumen: Sein
    // Schlüssel bliebe beim Benutzer liegen, bei jedem Lauf einer mehr. Darum steht jeder
    // abgelegte Schlüssel auf einem Merkzettel (mit der Nummer des Prozesses, dem er gehört),
    // und wer das nächste Mal einen sicheren Wirt aufmacht, räumt weg, was Prozessen gehört
    // hat, die es nicht mehr gibt.

    /// Ein Eintrag auf dem Merkzettel.
    #[derive(Clone, PartialEq)]
    struct Abgelegt {
        prozess: u32,
        art: u32,
        schalter: u32,
        anbieter: String,
        behaelter: String,
    }

    fn merkzettel() -> Option<std::path::PathBuf> {
        let ordner = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("oida");
        std::fs::create_dir_all(&ordner).ok()?;
        Some(ordner.join("tls-schluessel.txt"))
    }

    fn merkzettel_lesen() -> Vec<Abgelegt> {
        let Some(text) = merkzettel().and_then(|datei| std::fs::read_to_string(datei).ok()) else { return Vec::new() };
        text.lines()
            .filter_map(|zeile| {
                let teile: Vec<&str> = zeile.split('\t').collect();
                Some(Abgelegt {
                    prozess: teile.first()?.parse().ok()?,
                    art: teile.get(1)?.parse().ok()?,
                    schalter: teile.get(2)?.parse().ok()?,
                    anbieter: teile.get(3)?.to_string(),
                    behaelter: teile.get(4)?.to_string(),
                })
            })
            .collect()
    }

    fn merkzettel_schreiben(eintraege: &[Abgelegt]) {
        let Some(datei) = merkzettel() else { return };
        let text: String = eintraege
            .iter()
            .map(|e| format!("{}\t{}\t{}\t{}\t{}\n", e.prozess, e.art, e.schalter, e.anbieter, e.behaelter))
            .collect();
        let _ = std::fs::write(datei, text);
    }

    /// Läuft der Prozess mit dieser Nummer noch?
    fn lebt(prozess: u32) -> bool {
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const STILL_ACTIVE: u32 = 259;
        unsafe {
            let griff = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, prozess);
            if griff.is_null() {
                return false;
            }
            let mut code = 0u32;
            let gefragt = GetExitCodeProcess(griff, &mut code);
            CloseHandle(griff);
            gefragt != 0 && code == STILL_ACTIVE
        }
    }

    /// Löscht einen abgelegten Schlüssel.
    fn schluessel_weg(w: &Windows, eintrag: &Abgelegt) {
        let (anbieter, behaelter) = (breit(&eintrag.anbieter), breit(&eintrag.behaelter));
        unsafe {
            if eintrag.art == 0 {
                // Ein Schlüssel der neueren Art (CNG).
                let (mut offen, mut schluessel) = (0usize, 0usize);
                if (w.ncrypt_open_provider)(&mut offen, anbieter.as_ptr(), 0) == 0 {
                    if (w.ncrypt_open_key)(offen, &mut schluessel, behaelter.as_ptr(), 0, eintrag.schalter & CRYPT_MACHINE_KEYSET) == 0 {
                        // Das Löschen gibt den Griff auch frei.
                        (w.ncrypt_delete_key)(schluessel, 0);
                    }
                    (w.ncrypt_free)(offen);
                }
            } else {
                let mut weg = 0usize;
                (w.crypt_acquire_context)(
                    &mut weg,
                    behaelter.as_ptr(),
                    anbieter.as_ptr(),
                    eintrag.art,
                    CRYPT_DELETEKEYSET | (eintrag.schalter & CRYPT_MACHINE_KEYSET),
                );
            }
        }
    }

    /// # Safety
    /// `zeiger` muss auf einen Text zeigen, der mit 0 aufhört (oder null sein).
    unsafe fn text_ab(zeiger: *const u16) -> String {
        if zeiger.is_null() {
            return String::new();
        }
        let mut laenge = 0;
        unsafe {
            while *zeiger.add(laenge) != 0 {
                laenge += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(zeiger, laenge))
        }
    }

    /// Strg+C oder das Fenster geht zu: aufräumen, dann macht Windows, was es sonst auch täte.
    unsafe extern "system" fn bei_abbruch(_art: u32) -> i32 {
        super::super::aufraeumen();
        0
    }

    /// Zertifikat und Schlüssel, bei SChannel angemeldet.
    ///
    /// SChannel rechnet mit dem Schlüssel in einem anderen Prozess von Windows und findet ihn nur,
    /// wenn er abgelegt ist. Darum legt das Einlesen ihn beim Benutzer ab, und [`aufraeumen`]
    /// (am Ende des Programms) löscht ihn dort wieder.
    ///
    /// [`aufraeumen`]: Einstellung::aufraeumen
    pub struct Einstellung {
        anmeldung: SecHandle,
        zertifikat: Griff,
        lager: Griff,
        /// Wo der Schlüssel abgelegt ist (so steht er auch auf dem Merkzettel).
        abgelegt: Option<Abgelegt>,
        aufgeraeumt: AtomicBool,
    }

    unsafe impl Sync for Einstellung {}
    unsafe impl Send for Einstellung {}

    impl Einstellung {
        /// Liest Zertifikat und Schlüssel aus einer `.pfx`- oder `.p12`-Datei.
        pub fn laden(datei: &str, passwort: &str) -> Result<Arc<Einstellung>, String> {
            let roh = std::fs::read(datei).map_err(|_| format!("Des Zertifikat {datei} find i ned oda kaun's ned lesn."))?;
            let w = windows()?;
            unsafe {
                let klumpen = Klumpen { groesse: roh.len() as u32, daten: roh.as_ptr() };
                let lager = (w.pfx_import)(&klumpen, breit(passwort).as_ptr(), 0);
                if lager.is_null() {
                    return Err(if GetLastError() == ERROR_INVALID_PASSWORD {
                        format!("Des Passwort passt ned zu {datei} (oda de Datei is ned zum Lesn).")
                    } else {
                        format!("{datei} is ka Zertifikat mit Schlüssl (.pfx oda .p12).")
                    });
                }
                // Das Zertifikat, zu dem ein Schlüssel gehört (die anderen sind seine Kette).
                let mut zertifikat: Griff = std::ptr::null_mut();
                let mut abgelegt = None;
                loop {
                    zertifikat = (w.cert_enum)(lager, zertifikat);
                    if zertifikat.is_null() {
                        break;
                    }
                    let mut groesse = 0u32;
                    if (w.cert_property)(zertifikat, CERT_KEY_PROV_INFO_PROP_ID, std::ptr::null_mut(), &mut groesse) != 0 && groesse > 0 {
                        // Ein `CRYPT_KEY_PROV_INFO` samt den Texten, auf die es zeigt.
                        let mut platz = vec![0u64; (groesse as usize).div_ceil(8)];
                        if (w.cert_property)(zertifikat, CERT_KEY_PROV_INFO_PROP_ID, platz.as_mut_ptr() as *mut c_void, &mut groesse) != 0 {
                            let ort = &*(platz.as_ptr() as *const SchluesselOrt);
                            abgelegt = Some(Abgelegt {
                                prozess: GetCurrentProcessId(),
                                art: ort.art,
                                schalter: ort.schalter,
                                anbieter: text_ab(ort.anbieter),
                                behaelter: text_ab(ort.behaelter),
                            });
                        }
                        break;
                    }
                }
                if zertifikat.is_null() {
                    (w.cert_close_store)(lager, 0);
                    return Err(format!("In {datei} is ka Zertifikat mit an Schlüssl drin, der dazua passt."));
                }
                // Was abgeschossene Programme liegen gelassen haben, kommt jetzt weg; der eigene
                // Schlüssel kommt auf den Merkzettel.
                let mut zettel = merkzettel_lesen();
                zettel.retain(|eintrag| {
                    let lebt_noch = lebt(eintrag.prozess);
                    if !lebt_noch {
                        schluessel_weg(w, eintrag);
                    }
                    lebt_noch
                });
                zettel.extend(abgelegt.clone());
                merkzettel_schreiben(&zettel);
                SetConsoleCtrlHandler(Some(bei_abbruch), 1);
                let mut einstellung = Einstellung {
                    anmeldung: SecHandle::default(),
                    zertifikat,
                    lager,
                    abgelegt,
                    aufgeraeumt: AtomicBool::new(false),
                };
                let mut angaben: Anmeldung = std::mem::zeroed();
                angaben.version = SCHANNEL_CRED_VERSION;
                angaben.zertifikate = 1;
                angaben.zertifikat = &einstellung.zertifikat;
                angaben.schalter = SCH_USE_STRONG_CRYPTO;
                let mut ablauf = 0i64;
                let ergebnis = (w.acquire_credentials)(
                    std::ptr::null(),
                    breit("Microsoft Unified Security Protocol Provider").as_ptr(),
                    SECPKG_CRED_INBOUND,
                    std::ptr::null_mut(),
                    &mut angaben as *mut Anmeldung as *mut c_void,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &mut einstellung.anmeldung,
                    &mut ablauf,
                );
                if ergebnis != SEC_E_OK {
                    einstellung.aufraeumen();
                    return Err(format!("Windows nimmt des Zertifikat aus {datei} ned (Fehla {:#x}).", ergebnis as u32));
                }
                Ok(Arc::new(einstellung))
            }
        }

        /// Löscht den Schlüssel, den das Einlesen beim Benutzer abgelegt hat, und gibt alles frei.
        /// Verbindungen, die noch offen sind, können danach nichts Neues mehr aushandeln.
        pub fn aufraeumen(&self) {
            if self.aufgeraeumt.swap(true, Ordering::SeqCst) {
                return;
            }
            let Ok(w) = windows() else { return };
            unsafe {
                if self.anmeldung.unten != 0 || self.anmeldung.oben != 0 {
                    let mut anmeldung = self.anmeldung;
                    (w.free_credentials)(&mut anmeldung);
                }
                if let Some(abgelegt) = &self.abgelegt {
                    schluessel_weg(w, abgelegt);
                    let mut zettel = merkzettel_lesen();
                    zettel.retain(|eintrag| eintrag != abgelegt);
                    merkzettel_schreiben(&zettel);
                }
                (w.cert_free)(self.zertifikat);
                (w.cert_close_store)(self.lager, 0);
            }
        }
    }

    impl Drop for Einstellung {
        fn drop(&mut self) {
            self.aufraeumen();
        }
    }

    /// Was zum Lesen gehört: Verschlüsseltes, das noch kein ganzes Stück ist, und Entschlüsseltes,
    /// das noch niemand abgeholt hat.
    #[derive(Default)]
    struct Lese {
        roh: Vec<u8>,
        klar: Vec<u8>,
        stelle: usize,
        ende: bool,
    }

    /// Wie weit der Handschlag ist.
    enum Hand {
        Neu,
        Fertig(SecHandle, Groessen),
        Kaputt,
    }

    /// Eine verschlüsselte Verbindung zu einem Gast.
    ///
    /// Bei SChannel dürfen Verschlüsseln und Entschlüsseln zur selben Zeit laufen, jedes in einem
    /// Thread: So kann einer auf die nächste Nachricht warten, während ein anderer schreibt.
    pub struct TlsStrom {
        tcp: TcpStream,
        einstellung: Arc<Einstellung>,
        hand: Mutex<Hand>,
        lese: Mutex<Lese>,
        /// Immer nur einer schreibt, von Anfang bis Ende.
        schreiben: Mutex<()>,
    }

    impl TlsStrom {
        pub fn neu(tcp: TcpStream, einstellung: Arc<Einstellung>, wartezeit: Option<Duration>) -> io::Result<TlsStrom> {
            tcp.set_read_timeout(wartezeit)?;
            tcp.set_write_timeout(wartezeit)?;
            Ok(TlsStrom {
                tcp,
                einstellung,
                hand: Mutex::new(Hand::Neu),
                lese: Mutex::new(Lese::default()),
                schreiben: Mutex::new(()),
            })
        }

        /// Der Griff der Verbindung bei SChannel; beim ersten Mal wird dafür der Handschlag gemacht.
        fn bereit(&self) -> io::Result<(SecHandle, Groessen)> {
            let mut hand = sperre(&self.hand);
            match *hand {
                Hand::Fertig(kontext, groessen) => return Ok((kontext, groessen)),
                Hand::Kaputt => return Err(io::Error::new(io::ErrorKind::InvalidData, "TLS")),
                Hand::Neu => {}
            }
            *hand = Hand::Kaputt;
            let fertig = self.handschlag()?;
            *hand = Hand::Fertig(fertig.0, fertig.1);
            Ok(fertig)
        }

        fn handschlag(&self) -> io::Result<(SecHandle, Groessen)> {
            let w = windows().map_err(io::Error::other)?;
            let kaputt = || io::Error::new(io::ErrorKind::InvalidData, "TLS");
            let mut anmeldung = self.einstellung.anmeldung;
            let mut kontext = SecHandle::default();
            let mut hat_kontext = false;
            let mut roh: Vec<u8> = Vec::new();
            let mut mehr = true;
            loop {
                if mehr {
                    let mut stueck = [0u8; 16384];
                    let anzahl = (&self.tcp).read(&mut stueck)?;
                    if anzahl == 0 {
                        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
                    }
                    roh.extend_from_slice(&stueck[..anzahl]);
                }
                let mut hinein = [
                    Puffer { groesse: roh.len() as u32, art: SECBUFFER_TOKEN, daten: roh.as_mut_ptr() as *mut c_void },
                    Puffer { groesse: 0, art: SECBUFFER_EMPTY, daten: std::ptr::null_mut() },
                ];
                let mut hinein_liste = Pufferliste { version: 0, anzahl: 2, puffer: hinein.as_mut_ptr() };
                let mut heraus = [Puffer { groesse: 0, art: SECBUFFER_TOKEN, daten: std::ptr::null_mut() }];
                let mut heraus_liste = Pufferliste { version: 0, anzahl: 1, puffer: heraus.as_mut_ptr() };
                let (mut bekommen, mut ablauf) = (0u32, 0i64);
                let ergebnis = unsafe {
                    (w.accept)(
                        &mut anmeldung,
                        if hat_kontext { &mut kontext } else { std::ptr::null_mut() },
                        &mut hinein_liste,
                        WUENSCHE,
                        0,
                        &mut kontext,
                        &mut heraus_liste,
                        &mut bekommen,
                        &mut ablauf,
                    )
                };
                if ergebnis == SEC_E_INCOMPLETE_MESSAGE {
                    mehr = true;
                    continue;
                }
                // Was SChannel dem Gast sagen will (auch, warum es nicht weitergeht).
                let antwort = if heraus[0].daten.is_null() || heraus[0].groesse == 0 {
                    Ok(())
                } else {
                    let stueck = unsafe { std::slice::from_raw_parts(heraus[0].daten as *const u8, heraus[0].groesse as usize) };
                    let geschickt = (&self.tcp).write_all(stueck);
                    unsafe { (w.free_context_buffer)(heraus[0].daten) };
                    geschickt
                };
                if ergebnis != SEC_E_OK && ergebnis != SEC_I_CONTINUE_NEEDED {
                    if hat_kontext {
                        unsafe { (w.delete_context)(&mut kontext) };
                    }
                    return Err(kaputt());
                }
                hat_kontext = true;
                if let Err(fehler) = antwort {
                    unsafe { (w.delete_context)(&mut kontext) };
                    return Err(fehler);
                }
                // Was hinter dem verarbeiteten Stück noch gekommen ist, gehört zum nächsten.
                if hinein[1].art == SECBUFFER_EXTRA && hinein[1].groesse > 0 {
                    let rest = hinein[1].groesse as usize;
                    roh.drain(..roh.len() - rest.min(roh.len()));
                    mehr = false;
                } else {
                    roh.clear();
                    mehr = true;
                }
                if ergebnis == SEC_E_OK {
                    break;
                }
            }
            let mut groessen = Groessen::default();
            let gefragt = unsafe { (w.query_attributes)(&mut kontext, SECPKG_ATTR_STREAM_SIZES, &mut groessen as *mut Groessen as *mut c_void) };
            if gefragt != SEC_E_OK || groessen.hoechstens == 0 {
                unsafe { (w.delete_context)(&mut kontext) };
                return Err(kaputt());
            }
            // Was nach dem Handschlag schon da ist, ist der Anfang der Anfrage.
            sperre(&self.lese).roh = roh;
            Ok((kontext, groessen))
        }

        pub fn lesen(&self, ziel: &mut [u8]) -> io::Result<usize> {
            if ziel.is_empty() {
                return Ok(0);
            }
            let (mut kontext, _) = self.bereit()?;
            let w = windows().map_err(io::Error::other)?;
            let mut lese = sperre(&self.lese);
            loop {
                if lese.stelle < lese.klar.len() {
                    let anzahl = ziel.len().min(lese.klar.len() - lese.stelle);
                    let stelle = lese.stelle;
                    ziel[..anzahl].copy_from_slice(&lese.klar[stelle..stelle + anzahl]);
                    lese.stelle += anzahl;
                    if lese.stelle == lese.klar.len() {
                        lese.klar.clear();
                        lese.stelle = 0;
                    }
                    return Ok(anzahl);
                }
                if lese.ende {
                    return Ok(0);
                }
                if !lese.roh.is_empty() {
                    let leer = || Puffer { groesse: 0, art: SECBUFFER_EMPTY, daten: std::ptr::null_mut() };
                    let mut puffer = [
                        Puffer { groesse: lese.roh.len() as u32, art: SECBUFFER_DATA, daten: lese.roh.as_mut_ptr() as *mut c_void },
                        leer(),
                        leer(),
                        leer(),
                    ];
                    let mut liste = Pufferliste { version: 0, anzahl: 4, puffer: puffer.as_mut_ptr() };
                    let ergebnis = unsafe { (w.decrypt)(&mut kontext, &mut liste, 0, std::ptr::null_mut()) };
                    match ergebnis {
                        SEC_E_OK => {
                            // Entschlüsselt wird an Ort und Stelle: Die Puffer zeigen in `roh` hinein.
                            let mut klar = Vec::new();
                            let mut rest = Vec::new();
                            for p in &puffer {
                                if p.daten.is_null() || p.groesse == 0 {
                                    continue;
                                }
                                let stueck = unsafe { std::slice::from_raw_parts(p.daten as *const u8, p.groesse as usize) };
                                match p.art {
                                    SECBUFFER_DATA => klar = stueck.to_vec(),
                                    SECBUFFER_EXTRA => rest = stueck.to_vec(),
                                    _ => {}
                                }
                            }
                            lese.klar = klar;
                            lese.stelle = 0;
                            lese.roh = rest;
                            continue;
                        }
                        SEC_E_INCOMPLETE_MESSAGE => {}
                        // Der Gast hat sich verabschiedet.
                        SEC_I_CONTEXT_EXPIRED => {
                            lese.ende = true;
                            return Ok(0);
                        }
                        _ => {
                            lese.ende = true;
                            return Err(io::Error::new(io::ErrorKind::InvalidData, "TLS"));
                        }
                    }
                }
                let mut stueck = [0u8; 16384];
                let anzahl = (&self.tcp).read(&mut stueck)?;
                if anzahl == 0 {
                    lese.ende = true;
                    return Ok(0);
                }
                lese.roh.extend_from_slice(&stueck[..anzahl]);
            }
        }

        pub fn schreiben(&self, daten: &[u8]) -> io::Result<()> {
            let (mut kontext, groessen) = self.bereit()?;
            let w = windows().map_err(io::Error::other)?;
            let _einer = sperre(&self.schreiben);
            let (kopf, schluss) = (groessen.kopf as usize, groessen.schluss as usize);
            for stueck in daten.chunks(groessen.hoechstens as usize) {
                let mut alles = vec![0u8; kopf + stueck.len() + schluss];
                alles[kopf..kopf + stueck.len()].copy_from_slice(stueck);
                let anfang = alles.as_mut_ptr();
                let mut puffer = unsafe {
                    [
                        Puffer { groesse: kopf as u32, art: SECBUFFER_STREAM_HEADER, daten: anfang as *mut c_void },
                        Puffer { groesse: stueck.len() as u32, art: SECBUFFER_DATA, daten: anfang.add(kopf) as *mut c_void },
                        Puffer { groesse: schluss as u32, art: SECBUFFER_STREAM_TRAILER, daten: anfang.add(kopf + stueck.len()) as *mut c_void },
                        Puffer { groesse: 0, art: SECBUFFER_EMPTY, daten: std::ptr::null_mut() },
                    ]
                };
                let mut liste = Pufferliste { version: 0, anzahl: 4, puffer: puffer.as_mut_ptr() };
                if unsafe { (w.encrypt)(&mut kontext, 0, &mut liste, 0) } != SEC_E_OK {
                    return Err(io::Error::from(io::ErrorKind::BrokenPipe));
                }
                let laenge = (puffer[0].groesse + puffer[1].groesse + puffer[2].groesse) as usize;
                (&self.tcp).write_all(&alles[..laenge.min(alles.len())])?;
            }
            Ok(())
        }

        pub fn wartezeit_lesen(&self, zeit: Option<Duration>) {
            let _ = self.tcp.set_read_timeout(zeit);
        }

        /// Verabschiedet sich (beim Zumachen der eigenen Richtung) und macht die Verbindung zu.
        pub fn zumachen(&self, wie: Shutdown) {
            if !matches!(wie, Shutdown::Read) {
                let fertig = match *sperre(&self.hand) {
                    Hand::Fertig(kontext, _) => Some(kontext),
                    _ => None,
                };
                if let (Some(mut kontext), Ok(w)) = (fertig, windows()) {
                    let _einer = sperre(&self.schreiben);
                    let mut zeichen = SCHANNEL_SHUTDOWN;
                    let mut puffer = [Puffer { groesse: 4, art: SECBUFFER_TOKEN, daten: &mut zeichen as *mut u32 as *mut c_void }];
                    let mut liste = Pufferliste { version: 0, anzahl: 1, puffer: puffer.as_mut_ptr() };
                    let mut anmeldung = self.einstellung.anmeldung;
                    let mut heraus = [Puffer { groesse: 0, art: SECBUFFER_TOKEN, daten: std::ptr::null_mut() }];
                    let mut heraus_liste = Pufferliste { version: 0, anzahl: 1, puffer: heraus.as_mut_ptr() };
                    let (mut bekommen, mut ablauf) = (0u32, 0i64);
                    unsafe {
                        if (w.apply_control_token)(&mut kontext, &mut liste) == SEC_E_OK {
                            (w.accept)(
                                &mut anmeldung,
                                &mut kontext,
                                std::ptr::null_mut(),
                                WUENSCHE,
                                0,
                                &mut kontext,
                                &mut heraus_liste,
                                &mut bekommen,
                                &mut ablauf,
                            );
                            if !heraus[0].daten.is_null() {
                                let stueck = std::slice::from_raw_parts(heraus[0].daten as *const u8, heraus[0].groesse as usize);
                                let _ = (&self.tcp).write_all(stueck);
                                (w.free_context_buffer)(heraus[0].daten);
                            }
                        }
                    }
                }
            }
            let _ = self.tcp.shutdown(wie);
        }

        pub fn gegenueber(&self) -> io::Result<SocketAddr> {
            self.tcp.peer_addr()
        }
    }

    impl Drop for TlsStrom {
        fn drop(&mut self) {
            if let (Hand::Fertig(mut kontext, _), Ok(w)) = (std::mem::replace(&mut *sperre(&self.hand), Hand::Kaputt), windows()) {
                unsafe { (w.delete_context)(&mut kontext) };
            }
        }
    }
}
