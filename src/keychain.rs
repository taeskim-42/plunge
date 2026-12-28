use crate::cf::{self, Cf};
use crate::ffi::*;
use crate::secret::Secret;
use objc2::runtime::AnyObject;

const NOT_FOUND: i32 = -25300;
const DUPLICATE: i32 = -25299;
const MISSING_ENTITLEMENT: i32 = -34018;
const SERVICE: &str = "studio.darak.plunge.login";
const CONSENT: &str = "studio.darak.plunge.consent";
const ACCESS_GROUP: &str = "KC564L7GQ8.studio.darak.plunge";
const SEP: char = '\u{1f}';
const USER_PRESENCE: usize = 1;
pub const NEEDS_BUNDLE: &str =
    "saved logins need the packaged plunge (Plunge.app signed with its provisioning profile)";

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecClass: CFTypeRef;
    static kSecClassGenericPassword: CFTypeRef;
    static kSecAttrService: CFTypeRef;
    static kSecAttrAccount: CFTypeRef;
    static kSecAttrLabel: CFTypeRef;
    static kSecAttrAccessGroup: CFTypeRef;
    static kSecAttrAccessControl: CFTypeRef;
    static kSecAttrAccessible: CFTypeRef;
    static kSecAttrAccessibleWhenUnlockedThisDeviceOnly: CFTypeRef;
    static kSecUseDataProtectionKeychain: CFTypeRef;
    static kSecUseAuthenticationContext: CFTypeRef;
    static kSecValueData: CFTypeRef;
    static kSecReturnData: CFTypeRef;
    static kSecReturnAttributes: CFTypeRef;
    static kSecMatchLimit: CFTypeRef;
    static kSecMatchLimitAll: CFTypeRef;
    static kSecMatchLimitOne: CFTypeRef;
    fn SecItemCopyMatching(query: CFTypeRef, result: *mut CFTypeRef) -> i32;
    fn SecItemAdd(attributes: CFTypeRef, result: *mut CFTypeRef) -> i32;
    fn SecItemDelete(query: CFTypeRef) -> i32;
    fn SecAccessControlCreateWithFlags(
        alloc: CFTypeRef,
        protection: CFTypeRef,
        flags: usize,
        error: *mut CFTypeRef,
    ) -> CFTypeRef;
}

fn key(site: &str, account: &str) -> String {
    format!("{site}{SEP}{account}")
}

struct Base {
    service: Cf,
    group: Cf,
}

impl Base {
    fn new() -> Base {
        Base::of(SERVICE)
    }

    fn of(service: &str) -> Base {
        Base {
            service: cf::string(service),
            group: cf::string(ACCESS_GROUP),
        }
    }

    fn pairs(&self) -> Vec<(CFTypeRef, CFTypeRef)> {
        unsafe {
            vec![
                (kSecClass, kSecClassGenericPassword),
                (kSecAttrService, self.service.raw()),
                (kSecAttrAccessGroup, self.group.raw()),
                (kSecUseDataProtectionKeychain, kCFBooleanTrue),
            ]
        }
    }
}

fn status_text(status: i32) -> String {
    match status {
        MISSING_ENTITLEMENT => NEEDS_BUNDLE.to_string(),
        -128 => "the user cancelled".to_string(),
        -25308 => {
            "the keychain wanted to ask again; plunge only fills after one confirmation".to_string()
        }
        s => format!("the keychain refused (status {s})"),
    }
}

pub fn available() -> Result<(), String> {
    let base = Base::new();
    let mut pairs = base.pairs();
    unsafe {
        pairs.push((kSecReturnAttributes, kCFBooleanTrue));
        pairs.push((kSecMatchLimit, kSecMatchLimitOne));
    }
    let query = cf::dict(&pairs).ok_or("could not build the keychain query")?;
    let mut out: CFTypeRef = std::ptr::null();
    let status = unsafe { SecItemCopyMatching(query.raw(), &mut out) };
    let _ = Cf::owned(out);
    match status {
        0 | NOT_FOUND => Ok(()),
        s => Err(status_text(s)),
    }
}

pub fn remembers(what: &str) -> bool {
    let (base, account) = (Base::of(CONSENT), cf::string(what));
    let mut pairs = base.pairs();
    unsafe {
        pairs.push((kSecAttrAccount, account.raw()));
        pairs.push((kSecMatchLimit, kSecMatchLimitOne));
    }
    let found = |query: Cf| unsafe { SecItemCopyMatching(query.raw(), std::ptr::null_mut()) } == 0;
    cf::dict(&pairs).is_some_and(found)
}

pub fn remember(what: &str) -> Result<(), String> {
    let (base, account) = (Base::of(CONSENT), cf::string(what));
    let yes = cf::data(b"yes").ok_or("could not hold the answer")?;
    let mut add = base.pairs();
    unsafe {
        add.push((kSecAttrAccount, account.raw()));
        add.push((
            kSecAttrAccessible,
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
        ));
        add.push((kSecValueData, yes.raw()));
    }
    let attrs = cf::dict(&add).ok_or("could not build the keychain item")?;
    match unsafe { SecItemAdd(attrs.raw(), std::ptr::null_mut()) } {
        0 | DUPLICATE => Ok(()),
        s => Err(status_text(s)),
    }
}

pub fn forgets(what: &str) -> Result<bool, String> {
    delete(&Base::of(CONSENT), what)
}

pub fn saved() -> Vec<(String, String)> {
    let base = Base::new();
    let mut pairs = base.pairs();
    unsafe {
        pairs.push((kSecReturnAttributes, kCFBooleanTrue));
        pairs.push((kSecMatchLimit, kSecMatchLimitAll));
    }
    let Some(query) = cf::dict(&pairs) else {
        return Vec::new();
    };
    let mut out: CFTypeRef = std::ptr::null();
    if unsafe { SecItemCopyMatching(query.raw(), &mut out) } != 0 {
        return Vec::new();
    }
    let Some(found) = Cf::owned(out) else {
        return Vec::new();
    };
    let account_key = unsafe { kSecAttrAccount };
    let mut list: Vec<(String, String)> = cf::items(found.raw())
        .into_iter()
        .filter_map(|item| cf::as_string(cf::dict_get(item, account_key)))
        .filter_map(|k| {
            k.split_once(SEP)
                .map(|(s, a)| (s.to_string(), a.to_string()))
        })
        .collect();
    list.sort();
    list.dedup();
    list
}

pub fn accounts(site: &str) -> Vec<String> {
    saved()
        .into_iter()
        .filter(|(s, _)| s == site)
        .map(|(_, a)| a)
        .collect()
}

pub fn access_control() -> Result<Cf, String> {
    let mut error: CFTypeRef = std::ptr::null();
    let access = Cf::owned(unsafe {
        SecAccessControlCreateWithFlags(
            std::ptr::null(),
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            USER_PRESENCE,
            &mut error,
        )
    });
    let _ = Cf::owned(error);
    access.ok_or_else(|| "could not create the Touch ID rule for the item".to_string())
}

pub fn password(site: &str, account: &str, context: &AnyObject) -> Result<Secret, String> {
    objc2::rc::autoreleasepool(|_| read_password(site, account, context))
}

fn read_password(site: &str, account: &str, context: &AnyObject) -> Result<Secret, String> {
    let base = Base::new();
    let account_cf = cf::string(&key(site, account));
    let mut pairs = base.pairs();
    unsafe {
        pairs.push((kSecAttrAccount, account_cf.raw()));
        pairs.push((kSecReturnData, kCFBooleanTrue));
        pairs.push((kSecMatchLimit, kSecMatchLimitOne));
        pairs.push((
            kSecUseAuthenticationContext,
            context as *const AnyObject as CFTypeRef,
        ));
    }
    let query = cf::dict(&pairs).ok_or("could not build the keychain query")?;
    let mut out: CFTypeRef = std::ptr::null();
    match unsafe { SecItemCopyMatching(query.raw(), &mut out) } {
        0 => {
            let data = Cf::owned(out).ok_or("the keychain returned nothing")?;
            cf::data_bytes(data.raw())
                .map(Secret::from_bytes)
                .ok_or_else(|| "the keychain item holds no password".to_string())
        }
        NOT_FOUND => Err("no saved password".into()),
        s => Err(status_text(s)),
    }
}

fn delete(base: &Base, account_key: &str) -> Result<bool, String> {
    let account_cf = cf::string(account_key);
    let mut find = base.pairs();
    unsafe { find.push((kSecAttrAccount, account_cf.raw())) };
    let query = cf::dict(&find).ok_or("could not build the keychain query")?;
    match unsafe { SecItemDelete(query.raw()) } {
        0 => Ok(true),
        NOT_FOUND => Ok(false),
        s => Err(status_text(s)),
    }
}

pub fn save(site: &str, account: &str, password: &str) -> Result<(), String> {
    if account.trim().is_empty() {
        return Err("no account name was entered, so the login was not saved".into());
    }
    let base = Base::new();
    let account_key = key(site, account);
    let account_cf = cf::string(&account_key);
    let label = cf::string(&format!("plunge: {site}"));
    let data = cf::data(password.as_bytes()).ok_or("could not hold the password")?;
    let access = access_control()?;
    let mut add = base.pairs();
    unsafe {
        add.push((kSecAttrAccount, account_cf.raw()));
        add.push((kSecAttrLabel, label.raw()));
        add.push((kSecAttrAccessControl, access.raw()));
        add.push((kSecValueData, data.raw()));
    }
    let attrs = cf::dict(&add).ok_or("could not build the keychain item")?;
    let mut status = unsafe { SecItemAdd(attrs.raw(), std::ptr::null_mut()) };
    if status == DUPLICATE {
        delete(&base, &account_key)?;
        status = unsafe { SecItemAdd(attrs.raw(), std::ptr::null_mut()) };
    }
    match status {
        0 => Ok(()),
        s => Err(status_text(s)),
    }
}

pub fn forget(site: &str) -> Result<usize, String> {
    let base = Base::new();
    accounts(site).iter().try_fold(0, |gone, account| {
        Ok(gone + usize::from(delete(&base, &key(site, account))?))
    })
}
