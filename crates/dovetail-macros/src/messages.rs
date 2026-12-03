//! The build-time half of messages (M22, D0037): embedding a package's
//! `messages` folder, and checking a `tr!` call against its English file.
//! `dovetail-locale` reads the files fully at run time; this reads only
//! enough to find a message and its placeholders.

use std::path::{Path, PathBuf};

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitStr, Token};

/// The package's `messages` folder.
fn folder() -> syn::Result<PathBuf> {
  let manifest = std::env::var("CARGO_MANIFEST_DIR").map_err(|_| {
    syn::Error::new(
      Span::call_site(),
      "CARGO_MANIFEST_DIR is not set; build with Cargo",
    )
  })?;
  Ok(Path::new(&manifest).join("messages"))
}

/// `embed_messages!()`: each `messages/<tag>.ftl` as `("<tag>",
/// include_str!(..))`, in order of tag.
pub(crate) fn embed(input: TokenStream) -> syn::Result<TokenStream> {
  // With a folder, relative to the package, the files override another
  // package's, and need no English.
  let (folder, overriding) = if input.is_empty() {
    (folder()?, false)
  } else {
    let given: LitStr = syn::parse2(input)?;
    let manifest = std::env::var("CARGO_MANIFEST_DIR").map_err(|_| {
      syn::Error::new(
        given.span(),
        "CARGO_MANIFEST_DIR is not set; build with Cargo",
      )
    })?;
    (Path::new(&manifest).join(given.value()), true)
  };
  let error = |what: String| syn::Error::new(Span::call_site(), what);
  let entries = std::fs::read_dir(&folder)
    .map_err(|e| error(format!("cannot read {}: {e}; put the package's message files there, such as messages/en.ftl", folder.display())))?;
  let mut files: Vec<(String, PathBuf)> = Vec::new();
  for entry in entries {
    let path = entry.map_err(|e| error(e.to_string()))?.path();
    if path.extension().is_some_and(|e| e == "ftl")
      && let Some(tag) = path.file_stem().and_then(|s| s.to_str())
    {
      files.push((tag.to_owned(), path.clone()));
    }
  }
  files.sort();
  if !overriding && !files.iter().any(|(tag, _)| tag == "en") {
    return Err(error(format!(
      "{} has no en.ftl, which other languages fall back to",
      folder.display()
    )));
  }
  let items = files.iter().map(|(tag, path)| {
    let path = path.display().to_string();
    quote! { (#tag, ::core::include_str!(#path)) }
  });
  Ok(quote! { &[#(#items),*] })
}

/// What `check_message!` is given: the key, then the placeholders' names.
struct Call {
  key: LitStr,
  names: Vec<Ident>,
}

impl Parse for Call {
  fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
    let key = input.parse()?;
    let mut names = Vec::new();
    while !input.is_empty() {
      input.parse::<Token![,]>()?;
      if input.is_empty() {
        break;
      }
      names.push(input.parse()?);
    }
    Ok(Call { key, names })
  }
}

/// `check_message!("key", name, ..)`: an error unless English's messages
/// have `key`, and its placeholders are the names given.
pub(crate) fn check(input: TokenStream) -> syn::Result<TokenStream> {
  let call: Call = syn::parse2(input)?;
  let path = folder()?.join("en.ftl");
  let text = std::fs::read_to_string(&path).map_err(|e| {
    syn::Error::new(
      call.key.span(),
      format!("cannot read {}: {e}", path.display()),
    )
  })?;
  let key = call.key.value();
  let Some(used) = placeholders(&text, &key) else {
    return Err(syn::Error::new(
      call.key.span(),
      format!("there is no message `{key}` in messages/en.ftl"),
    ));
  };
  let given: Vec<String> = call
    .names
    .iter()
    .map(ToString::to_string)
    .collect();
  let mut errors: Option<syn::Error> = None;
  let mut add = |e: syn::Error| match &mut errors {
    Some(all) => all.combine(e),
    None => errors = Some(e),
  };
  for name in &call.names {
    if !used.contains(&name.to_string()) {
      add(syn::Error::new(
        name.span(),
        format!("`{key}` has no placeholder `${name}`"),
      ));
    }
  }
  let missing: Vec<String> = used
    .iter()
    .filter(|u| !given.contains(u))
    .map(|u| format!("{u} = .."))
    .collect();
  if !missing.is_empty() {
    add(syn::Error::new(
      call.key.span(),
      format!("`{key}` needs {}", missing.join(", ")),
    ));
  }
  if let Some(errors) = errors {
    return Err(errors);
  }
  // Builds again when the file changes.
  let path = path.display().to_string();
  Ok(quote! { const _: &str = ::core::include_str!(#path); })
}

/// The names of the placeholders `key` uses in the message file `text`,
/// in order and without repeats, or `None` when it has no such message.
/// `key` is a message's name, or `name.attribute`.
pub(crate) fn placeholders(
  text: &str,
  key: &str,
) -> Option<Vec<String>> {
  let (id, attribute) = match key.split_once('.') {
    Some((id, a)) => (id, Some(a)),
    None => (key, None),
  };
  let lines: Vec<&str> = text.lines().collect();
  let start = lines.iter().position(|l| {
    l.strip_prefix(id)
      .is_some_and(|rest| rest.trim_start().starts_with('='))
  })?;
  let mut end = start + 1;
  while end < lines.len() {
    let l = lines[end];
    if l.trim().is_empty() || l.starts_with([' ', '\t', '}']) {
      end += 1;
    } else {
      break;
    }
  }
  // The text of the part asked for.
  let mut part = String::new();
  let mut current: Option<&str> = None;
  for (n, line) in lines[start..end].iter().enumerate() {
    let text = if n == 0 {
      line.split_once('=').map_or("", |(_, v)| v)
    } else if let Some((name, value)) = attribute_line(line) {
      current = Some(name);
      value
    } else {
      line
    };
    if current == attribute {
      part.push_str(text);
      part.push('\n');
    }
  }
  if part.trim().is_empty() {
    return None;
  }
  let mut names: Vec<String> = Vec::new();
  let mut rest = part.as_str();
  while let Some(at) = rest.find('$') {
    rest = &rest[at + 1..];
    let name: String = rest
      .chars()
      .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
      .collect();
    if !name.is_empty() && !names.contains(&name) {
      names.push(name);
    }
  }
  Some(names)
}

/// An attribute's line, `    .name = value`: its name and value.
fn attribute_line(line: &str) -> Option<(&str, &str)> {
  let rest = line.trim_start().strip_prefix('.')?;
  let (name, value) = rest.split_once('=')?;
  let name = name.trim_end();
  (!name.is_empty()
    && name
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
  .then_some((name, value))
}

#[cfg(test)]
mod tests {
  use super::placeholders;

  const FILE: &str = "# Comment\n\
    hello = Hello, { $name }!\n\
    save = Save\n    .tooltip = Save { $what } as { $what }\n\
    files = { $count ->\n    [one] One file in { $folder }\n   *[other] { $count } files\n}\n\
    title =\n    .label = Title\n";

  fn names(key: &str) -> Option<Vec<&'static str>> {
    placeholders(FILE, key).map(|v| v.into_iter().map(|s| &*s.leak()).collect())
  }

  #[test]
  fn placeholders_are_found_for_messages_and_attributes() {
    assert_eq!(names("hello"), Some(vec!["name"]));
    assert_eq!(names("save"), Some(vec![]));
    assert_eq!(names("save.tooltip"), Some(vec!["what"]));
    assert_eq!(names("files"), Some(vec!["count", "folder"]));
    assert_eq!(names("title.label"), Some(vec![]));
  }

  #[test]
  fn missing_messages_and_parts_are_none() {
    assert_eq!(names("goodbye"), None);
    assert_eq!(names("hell"), None);
    assert_eq!(names("save.label"), None);
    assert_eq!(names("title"), None);
  }
}
