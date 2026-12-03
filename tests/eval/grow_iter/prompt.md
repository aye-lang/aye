This directory holds `checklist`, a command-line program in Aye (`main.aye`
and `outline.aye`, one module; `aye build . -o checklist` builds it). It
reads an indented checklist from standard input and prints it; the comment
at the top of `main.aye` describes the input and the three commands
`print`, `total` and `leaves`. Do not change how they behave on input
without templates.

Add templates to it, for all three commands:

- A top-level item whose text is `template NAME` defines a template named
  `NAME` (the rest of the text after `template `). The template item and
  everything under it are not part of the checklist: no command shows or
  counts them. A template may come before or after the items that use it.
- An item whose text is `use NAME` is replaced, at its place among its
  siblings, by copies of the items under `template NAME` (with everything
  under them), in their order and one level deeper for each level the `use`
  item is deeper than the template's items. A template with no items makes
  the `use` item disappear. A `use` item may be at any depth, also at the
  top level.
- The items of a template may themselves contain `use` items, which are
  replaced in the same way in every copy. Templates never use themselves,
  directly or through other templates.
- A `~N` estimate on a `template` or `use` line is ignored; the estimates
  of the copied items count as usual. A `use` item never has items under
  it, and template names are distinct.
- When a `use` item (anywhere, also inside a template) names no template,
  print `unknown template NAME` to standard error, print nothing to
  standard output, and exit with status 1.
- The program must not leak memory, and must work for large checklists
  (thousands of items, templates used hundreds of times).

Example input:

```
release
  use review
  build ~5
    parser ~15
    use review
template review
  read ~10
  use sign
  comment ~5
template sign
  sign off ~1
```

`checklist print`:

```
1 release (52 min)
  1.1 read (10 min)
  1.2 sign off (1 min)
  1.3 comment (5 min)
  1.4 build (36 min)
    1.4.1 parser (15 min)
    1.4.2 read (10 min)
    1.4.3 sign off (1 min)
    1.4.4 comment (5 min)
```

`checklist total`:

```
52 min in 9 items
```

`checklist leaves`:

```
release / read (10 min)
release / sign off (1 min)
release / comment (5 min)
release / build / parser (15 min)
release / build / read (10 min)
release / build / sign off (1 min)
release / build / comment (5 min)
```

With the line `use deploy` added under `release`, every command prints
`unknown template deploy` to standard error and exits with status 1.
