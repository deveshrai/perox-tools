A layout of rows and columns: labels in one column and fields in the next, a keypad, a form. Each child goes in a cell, and the cells line up across rows.

## Tips

- Put each row's children in a `Row { }`, as above, or give each child `row` and `col` (from 0). `colspan` and `rowspan` let a child cover several cells.
- A column is as wide as its widest cell; spare width goes to the columns whose children have `horizontal-stretch`.
