A layout that stacks its children in a column, top to bottom, with the style's padding round the edge and spacing between them. It's the usual outer layout of a window or a form.

## Tips

- Children get their preferred height; spare height goes to those with `vertical-stretch` (a `TextEdit` or a list usually wants `vertical-stretch: 1`).
- `alignment: start` keeps the children at the top instead of spreading them out.
- `VerticalLayout` is the same without the style's padding and spacing, for precise layouts.
