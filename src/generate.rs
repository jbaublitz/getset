use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use syn::{
    self, Expr, Field, Lit, Meta, MetaNameValue, Visibility, ext::IdentExt, spanned::Spanned,
};

use self::GenMode::{Get, GetClone, GetCopy, GetMut, Set, SetWith};
use super::parse_attr;

pub struct GenParams {
    pub mode: GenMode,
    pub global_attr: Option<Meta>,
}

#[derive(PartialEq, Eq, Copy, Clone)]
pub enum GenMode {
    Get,
    GetClone,
    GetCopy,
    GetMut,
    Set,
    SetWith,
}

impl GenMode {
    pub fn name(self) -> &'static str {
        match self {
            Get => "get",
            GetClone => "get_clone",
            GetCopy => "get_copy",
            GetMut => "get_mut",
            Set => "set",
            SetWith => "set_with",
        }
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Get | GetClone | GetCopy | GetMut => "",
            Set => "set_",
            SetWith => "with_",
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Get | GetClone | GetCopy | Set | SetWith => "",
            GetMut => "_mut",
        }
    }

    fn is_get(self) -> bool {
        match self {
            Get | GetClone | GetCopy | GetMut => true,
            Set | SetWith => false,
        }
    }
}

// Helper function to extract string from Expr
fn expr_to_string(expr: &Expr) -> Option<String> {
    if let Expr::Lit(expr_lit) = expr {
        if let Lit::Str(s) = &expr_lit.lit {
            Some(s.value())
        } else {
            None
        }
    } else {
        None
    }
}

// Helper function to parse visibility
fn parse_vis_str(s: &str, span: proc_macro2::Span) -> syn::Result<Visibility> {
    match syn::parse_str(s) {
        Ok(vis) => Ok(vis),
        Err(e) => Err(syn::Error::new(
            span,
            format!("Invalid visibility found: {}", e),
        )),
    }
}

// Helper function to parse visibility attribute
pub fn parse_visibility(attr: Option<&Meta>, meta_name: &str) -> syn::Result<Option<Visibility>> {
    let meta = match attr {
        Some(m) => m,
        None => return Ok(None),
    };
    let Meta::NameValue(MetaNameValue { value, path, .. }) = meta else {
        return Ok(None);
    };

    if !path.is_ident(meta_name) {
        return Ok(None);
    }

    let value_str = match expr_to_string(value) {
        Some(v) => v,
        None => return Ok(None),
    };
    let mut parts = value_str.split(' ');
    let mut vis_str = match parts.find(|v| *v != "with_prefix") {
        Some(v) => v.to_string(),
        None => return Ok(None),
    };
    // `pub(in path)` contains a space: extend until the parentheses are closed.
    while vis_str.matches('(').count() > vis_str.matches(')').count() {
        match parts.next() {
            Some(v) => {
                vis_str.push(' ');
                vis_str.push_str(v);
            }
            None => break,
        }
    }

    parse_vis_str(&vis_str, value.span()).map(Some)
}

/// Some users want legacy/compatibility.
/// (Getters are often prefixed with `get_`)
fn has_prefix_attr(f: &Field, params: &GenParams) -> syn::Result<bool> {
    // helper function to check if meta has `with_prefix` attribute
    let meta_has_prefix = |meta: &Meta| -> bool {
        if let Meta::NameValue(name_value) = meta
            && let Some(s) = expr_to_string(&name_value.value)
        {
            return s.split(" ").any(|v| v == "with_prefix");
        }
        false
    };

    let field_attrs = f
        .attrs
        .iter()
        .filter_map(|attr| parse_attr(attr, params.mode).transpose())
        .collect::<syn::Result<Vec<_>>>()?;
    let field_attr_has_prefix = field_attrs
        .into_iter()
        .find(|meta| {
            meta.path().is_ident("get")
                || meta.path().is_ident("get_clone")
                || meta.path().is_ident("get_copy")
                || meta.path().is_ident("get_mut")
        })
        .as_ref()
        .is_some_and(meta_has_prefix);

    let global_attr_has_prefix = params.global_attr.as_ref().is_some_and(meta_has_prefix);

    Ok(field_attr_has_prefix || global_attr_has_prefix)
}

pub fn implement(field: &Field, params: &GenParams) -> syn::Result<TokenStream2> {
    let field_name = field
        .ident
        .clone()
        .ok_or_else(|| syn::Error::new(field.span(), "Expected the field to have a name"))?;

    let fn_name = if !has_prefix_attr(field, params)?
        && (params.mode.is_get())
        && params.mode.suffix().is_empty()
        && field_name.to_string().starts_with("r#")
    {
        field_name.clone()
    } else {
        Ident::new(
            &format!(
                "{}{}{}{}",
                if has_prefix_attr(field, params)? && (params.mode.is_get()) {
                    "get_"
                } else {
                    ""
                },
                params.mode.prefix(),
                field_name.unraw(),
                params.mode.suffix()
            ),
            Span::call_site(),
        )
    };
    let ty = field.ty.clone();

    let doc = field.attrs.iter().filter(|v| v.meta.path().is_ident("doc"));

    let attr = field
        .attrs
        .iter()
        .filter_map(|v| parse_attr(v, params.mode).transpose())
        .next_back()
        .transpose()?
        .or_else(|| params.global_attr.clone());

    let visibility = parse_visibility(attr.as_ref(), params.mode.name())?;
    match attr {
        // Generate nothing for skipped field
        Some(meta) if meta.path().is_ident("skip") => Ok(quote! {}),
        Some(_) => match params.mode {
            Get => Ok(quote! {
                #(#doc)*
                #[inline(always)]
                #visibility fn #fn_name(&self) -> &#ty {
                    &self.#field_name
                }
            }),
            GetClone => Ok(quote! {
                #(#doc)*
                #[inline(always)]
                #visibility fn #fn_name(&self) -> #ty {
                    self.#field_name.clone()
                }
            }),
            GetCopy => Ok(quote! {
                #(#doc)*
                #[inline(always)]
                #visibility fn #fn_name(&self) -> #ty {
                    self.#field_name
                }
            }),
            Set => Ok(quote! {
                #(#doc)*
                #[inline(always)]
                #visibility fn #fn_name(&mut self, val: #ty) -> &mut Self {
                    self.#field_name = val;
                    self
                }
            }),
            GetMut => Ok(quote! {
                #(#doc)*
                #[inline(always)]
                #visibility fn #fn_name(&mut self) -> &mut #ty {
                    &mut self.#field_name
                }
            }),
            SetWith => Ok(quote! {
                #(#doc)*
                #[inline(always)]
                #visibility fn #fn_name(mut self, val: #ty) -> Self {
                    self.#field_name = val;
                    self
                }
            }),
        },
        None => Ok(quote! {}),
    }
}

pub fn implement_for_unnamed(field: &Field, params: &GenParams) -> syn::Result<TokenStream2> {
    let doc = field.attrs.iter().filter(|v| v.meta.path().is_ident("doc"));
    let attr = field
        .attrs
        .iter()
        .filter_map(|v| parse_attr(v, params.mode).transpose())
        .next_back()
        .transpose()?
        .or_else(|| params.global_attr.clone());
    let ty = field.ty.clone();
    let visibility = parse_visibility(attr.as_ref(), params.mode.name())?;

    match attr {
        // Generate nothing for skipped field
        Some(meta) if meta.path().is_ident("skip") => Ok(quote! {}),
        Some(_) => match params.mode {
            Get => {
                let fn_name = Ident::new("get", Span::call_site());
                Ok(quote! {
                    #(#doc)*
                    #[inline(always)]
                    #visibility fn #fn_name(&self) -> &#ty {
                        &self.0
                    }
                })
            }
            GetClone => {
                let fn_name = Ident::new("get", Span::call_site());
                Ok(quote! {
                    #(#doc)*
                    #[inline(always)]
                    #visibility fn #fn_name(&self) -> #ty {
                        self.0.clone()
                    }
                })
            }
            GetCopy => {
                let fn_name = Ident::new("get", Span::call_site());
                Ok(quote! {
                    #(#doc)*
                    #[inline(always)]
                    #visibility fn #fn_name(&self) -> #ty {
                        self.0
                    }
                })
            }
            Set => {
                let fn_name = Ident::new("set", Span::call_site());
                Ok(quote! {
                    #(#doc)*
                    #[inline(always)]
                    #visibility fn #fn_name(&mut self, val: #ty) -> &mut Self {
                        self.0 = val;
                        self
                    }
                })
            }
            GetMut => {
                let fn_name = Ident::new("get_mut", Span::call_site());
                Ok(quote! {
                    #(#doc)*
                    #[inline(always)]
                    #visibility fn #fn_name(&mut self) -> &mut #ty {
                        &mut self.0
                    }
                })
            }
            SetWith => {
                let fn_name = Ident::new("set_with", Span::call_site());
                Ok(quote! {
                    #(#doc)*
                    #[inline(always)]
                    #visibility fn #fn_name(mut self, val: #ty) -> Self {
                        self.0 = val;
                        self
                    }
                })
            }
        },
        None => Ok(quote! {}),
    }
}
