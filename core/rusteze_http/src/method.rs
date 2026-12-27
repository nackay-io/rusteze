use std::str::FromStr;
use std::fmt;

// n'utiliser que des octets

crate::define_methods! {
    Get,             "GET",       false,  true,   true,      true,
    Head,            "HEAD",      false,  true,   true,      true,
    Post,            "POST",      true,   false,  false,     false,
    Put,             "PUT",       true,   false,  true,      false,
    Delete,          "DELETE",    true,   false,  true,      false,
    Patch,           "PATCH",     true,   false,  false,     false,
    Options,         "OPTIONS",   false,  true,   true,      false,
}// enum variant     method name  body    safe    idempotent cacheable

const fn const_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

#[macro_export]
macro_rules! define_methods {
    (
        $(
            $variant:ident,
            $name:expr,
            $has_body:expr,
            $safe:expr,
            $idempotent:expr,
            $cacheable:expr
        ),* $(,)?
    ) => {
        #[derive(PartialEq, Eq, Copy, Debug, Clone)]
        pub enum Method {
            $( $variant, )*
        }

        impl Method {
            pub const fn as_str(self) -> &'static str {
                match self {
                    $( Method::$variant => $name, )*
                }
            }

            pub const fn has_body(self) -> bool {
                match self {
                    $( Method::$variant => $has_body, )*
                }
            }

            pub const fn is_safe(self) -> bool {
                match self {
                    $( Method::$variant => $safe, )*
                }
            }

            pub const fn is_idempotent(self) -> bool {
                match self {
                    $( Method::$variant => $idempotent, )*
                }
            }

            pub const fn is_cacheable(self) -> bool {
                match self {
                    $( Method::$variant => $cacheable, )*
                }
            }

            pub const fn try_from_str(s: &str) -> Option<Method> {
                let bytes = s.as_bytes();
                $(
                    if const_eq_bytes(bytes, $name.as_bytes()) {
                        return Some(Method::$variant);
                    }
                )*
                None
            }

            pub const fn from_str_macro(s: &str) -> Method {
                match Self::try_from_str(s) {
                    Some(m) => m,
                    None => panic!("Method implemented in the macro are not implemented in the source code."),
                }
            }
        }
    };
}

impl Method {
    pub const fn matches(self, route_method: Method) -> bool {
        matches!(
            (self, route_method),
            (Method::Head, Method::Get)
        ) || (self as u8 == route_method as u8)
    }

    pub const fn has_response_body(self) -> bool {
        matches!(self, Method::Head)
    }
}

impl FromStr for Method {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from_str(s).ok_or("Request method is wrong")
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Default for Method {
    fn default() -> Self {
        Method::Get
    }
}