use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Int,
    Decimal,
    Byte,
    Long,
    Bool,
    String,
    Void,
    Bytes,
    InputStream,
    OutputStream,
    FileStream,
    Async(Box<Type>),
    Channel(Box<Type>),
    Stream(Box<Type>),
    Sequence(Box<Type>),
    Orm {
        model: String,
        kind: crate::orm::Kind,
        joins: Vec<(String, String)>,
    },
    Class {
        name: std::string::String,
    },

    Nullable(Box<Type>),
    AnonymousObject {
        field_types: Vec<(std::string::String, Type)>,
    },
    Function {
        params: Vec<Type>,
        return_type: Box<Type>,
    },
}

impl Type {
    /// Common value representation for conditional branches; nullability is preserved.
    pub fn conditional_result(a: &Type, b: &Type) -> Option<Type> {
        if a == &Type::Void || b == &Type::Void {
            return None;
        }
        if a == b {
            return Some(a.clone());
        }
        match (a, b) {
            (Type::Nullable(inner), other) | (other, Type::Nullable(inner))
                if **inner == Type::Void =>
            {
                Some(if matches!(other, Type::Nullable(_)) {
                    other.clone()
                } else {
                    Type::Nullable(Box::new(other.clone()))
                })
            }
            (Type::Nullable(a), Type::Nullable(b)) => {
                Self::conditional_result(a, b).map(|ty| Type::Nullable(Box::new(ty)))
            }
            (Type::Nullable(inner), other) | (other, Type::Nullable(inner)) => {
                Self::conditional_result(inner, other).map(|ty| Type::Nullable(Box::new(ty)))
            }
            (Type::Decimal, Type::Int | Type::Long | Type::Byte)
            | (Type::Int | Type::Long | Type::Byte, Type::Decimal) => Some(Type::Decimal),
            (Type::Long, Type::Int | Type::Byte) | (Type::Int | Type::Byte, Type::Long) => {
                Some(Type::Long)
            }
            (Type::Int, Type::Byte) | (Type::Byte, Type::Int) => Some(Type::Int),
            _ => None,
        }
    }

    pub fn nullable_scalar_inner(&self) -> Option<&Type> {
        match self {
            Type::Nullable(inner)
                if matches!(
                    inner.as_ref(),
                    Type::Int | Type::Long | Type::Byte | Type::Bool | Type::Decimal
                ) =>
            {
                Some(inner)
            }
            _ => None,
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Int => write!(f, "int"),
            Type::Decimal => write!(f, "decimal"),
            Type::Byte => write!(f, "byte"),
            Type::Long => write!(f, "long"),
            Type::Bool => write!(f, "bool"),
            Type::String => write!(f, "string"),
            Type::Void => write!(f, "void"),
            Type::Bytes => write!(f, "Bytes"),
            Type::InputStream => write!(f, "InputStream"),
            Type::OutputStream => write!(f, "OutputStream"),
            Type::FileStream => write!(f, "FileStream"),
            Type::Async(result) => write!(f, "(Async of {})", result),
            Type::Channel(element) => write!(f, "(Channel of {})", element),
            Type::Stream(element) => write!(f, "(Stream of {})", element),
            Type::Sequence(element) => write!(f, "(List of {})", element),
            Type::Class { name } => write!(f, "{}", name),
            Type::Orm { model, kind, .. } => write!(f, "({} of {})", kind.class(), model),

            Type::Nullable(inner) => write!(f, "{}?", inner),
            Type::AnonymousObject { field_types } => {
                let fields_str = field_types
                    .iter()
                    .map(|(n, t)| format!("{}: {}", n, t))
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(f, "{{ {} }}", fields_str)
            }
            Type::Function {
                params,
                return_type,
            } => {
                let params_str = params
                    .iter()
                    .map(|p| p.to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(f, "Func({}) => {}", params_str, return_type)
            }
        }
    }
}
