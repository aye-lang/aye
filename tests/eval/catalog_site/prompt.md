Build a static website for a field guide. Run the program as `catalog INPUT`
in an existing empty output directory. INPUT is a UTF-8 TSV file supplied
by the caller. Each row holds a slug, title and description in that order.
Slugs are nonempty and unique. They contain only lowercase ASCII letters,
digits and hyphens. The slug `index` is reserved and never occurs. Titles and descriptions may contain Unicode and literal HTML
characters. Fields contain no tabs or line breaks. The input may have
zero rows and the last row may end without a newline.

Write `index.html` with the page title and h1 “Field guide”. Include a
list linking once to each `SLUG.html` in input order. Each link's visible
text must be its title. For each row write `SLUG.html` with its title as
the page title and h1, the description as a paragraph, and a link back
to `index.html` labelled “Field guide”. Set the HTML document language
to English. Render input as text so markup characters display literally.
Use relative links. All pages must work when opened from disk.

Write `main.aye` using the Aye website framework's HTML writer. The
project manifest declares the dependency `web`.
