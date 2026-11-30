A layout that puts its children in a row, left to right, with the style's padding and spacing. Use it for a row of buttons, or a label beside a field.

## Tips

- `alignment: end` pushes the children to the right: the usual place for a dialog's buttons.
- Give the one child that should take the spare width `horizontal-stretch: 1` (a `LineEdit` beside a button, say).
- `HorizontalLayout` is the same without the style's padding and spacing.
