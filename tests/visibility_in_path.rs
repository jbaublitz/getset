// Tests for `pub(in path)` visibility, which contains a space.

#[macro_use]
extern crate getset;

pub mod outer {
    pub mod inner {
        #[derive(Getters, CloneGetters, CopyGetters, MutGetters, Setters, WithSetters, Default)]
        pub struct Fields {
            #[getset(get = "pub(in crate::outer)")]
            get: usize,

            #[getset(get_clone = "pub(in crate::outer)")]
            get_clone: usize,

            #[getset(get_copy = "pub(in crate::outer)")]
            get_copy: usize,

            #[getset(get_mut = "pub(in crate::outer)")]
            get_mut: usize,

            #[getset(set = "pub(in crate::outer)")]
            set: usize,

            #[getset(set_with = "pub(in crate::outer)")]
            set_with: usize,
        }

        #[derive(Getters, MutGetters, Default)]
        pub struct Prefixed {
            #[getset(get = "pub(in crate::outer) with_prefix")]
            prefix_after: usize,

            #[getset(get = "with_prefix pub(in crate::outer)")]
            prefix_before: usize,

            #[getset(get_mut = "pub(in crate::outer) with_prefix")]
            mut_prefix_after: usize,

            #[getset(get_mut = "with_prefix pub(in crate::outer)")]
            mut_prefix_before: usize,
        }

        #[derive(Getters, Setters, Default)]
        #[getset(get = "pub(in crate::outer)", set = "pub(in crate::outer)")]
        pub struct StructLevel {
            field: usize,
        }

        #[derive(Getters, Default)]
        #[getset(get = "pub(in crate::outer) with_prefix")]
        pub struct StructLevelPrefixed {
            field: usize,
        }

        #[derive(Getters, Default)]
        #[getset(get = "with_prefix pub(in crate::outer)")]
        pub struct StructLevelPrefixedBefore {
            field: usize,
        }
    }

    use self::inner::*;

    pub fn fields() -> usize {
        let mut f = Fields::default();
        *f.get_mut_mut() = 1;
        f.set_set(2);
        let f = f.with_set_with(3);
        *f.get() + f.get_clone() + f.get_copy()
    }

    pub fn prefixed() -> usize {
        let mut p = Prefixed::default();
        *p.get_mut_prefix_after_mut() = 1;
        *p.get_mut_prefix_before_mut() = 2;
        *p.get_prefix_after() + *p.get_prefix_before()
    }

    pub fn struct_level() -> usize {
        let mut s = StructLevel::default();
        s.set_field(4);
        *s.field()
            + *StructLevelPrefixed::default().get_field()
            + *StructLevelPrefixedBefore::default().get_field()
    }
}

#[test]
fn test_fields() {
    assert_eq!(outer::fields(), 0);
}

#[test]
fn test_prefixed() {
    assert_eq!(outer::prefixed(), 0);
}

#[test]
fn test_struct_level() {
    assert_eq!(outer::struct_level(), 4);
}
