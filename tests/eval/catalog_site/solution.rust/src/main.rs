use std::fmt::Write;
use std::{env, fs, io};

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn head(title: &str) -> String {
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>{title}</title></head><body><h1>{title}</h1>"#
    )
}

fn main() -> io::Result<()> {
    let path = env::args_os().nth(1).ok_or(io::ErrorKind::InvalidInput)?;
    let data = fs::read_to_string(path)?;
    let mut index = head("Field guide");
    index.push_str("<ul>");
    for row in data.lines() {
        let mut fields = row.split('\t');
        let slug = fields.next().ok_or(io::ErrorKind::InvalidData)?;
        let title = escape(fields.next().ok_or(io::ErrorKind::InvalidData)?);
        let description = escape(fields.next().ok_or(io::ErrorKind::InvalidData)?);
        write!(index, r#"<li><a href="{slug}.html">{title}</a></li>"#).unwrap();
        let page = format!(
            r#"{}<p>{description}</p><a href="index.html">Field guide</a></body></html>"#,
            head(&title)
        );
        fs::write(format!("{slug}.html"), page)?;
    }
    index.push_str("</ul></body></html>");
    fs::write("index.html", index)
}
