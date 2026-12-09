# Walkthrough: Tip Splitter

From an empty form to a finished app: type a bill, pick a tip and the number of people, and see what each person pays. About 20 minutes.

![The finished Tip Splitter](../img/walkthroughs/tip-splitter/12-running.png)

You'll learn to:
- place widgets in layouts and set their properties in the inspector;
- make properties readable and writable from Rust (**Use from code**);
- wire events to Rust methods, and write those methods;
- test a piece of the logic.

The finished app is in `walkthroughs/tip-splitter`, if you want to compare.

## 1. Make the app

1. Choose **File › New App…**.
2. Pick **Empty Form**.
3. Press **Choose Folder and Create…**, go to where you keep projects, and type `tip-splitter` as the new folder's name. The folder's name becomes the app's name.

PeroxIDE makes the app and opens its window, `ui/main_window.slint`, in the designer. The form is empty apart from a **VerticalBox**: a layout that stacks what you put in it from the top down and keeps it tidy as the window is resized.

![The empty form](../img/walkthroughs/tip-splitter/01-empty-form.png)

The parts you'll use:
- **Widgets** (the palette), on the left;
- the **canvas** in the middle;
- **Objects** (the tree of everything on the form) and the **inspector** on the right.

## 2. Name the window

1. In **Objects**, click **MainWindow**.
2. In the inspector, set **title** to `Tip Splitter`. The title bar on the canvas changes as you type.
3. Set **preferred-width** to `420px` and **preferred-height** to `520px`.

The preferred size is the size the window opens at; people can still resize it.

## 3. A heading

1. In **Widgets**, find **Text** (type `text` in **Filter** to find it quickly).
2. Drag it onto the canvas and drop it inside the window. It goes into the VerticalBox, at the top.
3. With the new text selected, set its **Name**, at the top of the inspector, to `heading`.
4. Set **text** to `Split the bill`.
5. Set **font-size** to `24px` and **font-weight** to `700` (bold).

![The heading on the form](../img/walkthroughs/tip-splitter/03-heading.png)

A name (an *id*) is how other elements and your Rust code refer to an element. The heading doesn't strictly need one, but naming things makes the Objects tree easy to read.

## 4. The bill

Each input sits on a row: a label on the left, the field on the right. A **HorizontalBox** makes a row.

1. Drag a **HorizontalBox** from **Widgets** (under *Layouts*) onto the form, below the heading. Name it `bill_row`.
2. Drag a **Text** into the row. Set its **text** to `Bill`, its **width** to `90px` (so the labels line up) and **vertical-alignment** to `center`.
3. Drag a **LineEdit** into the row, after the label. Name it `bill`.
4. Set its **placeholder-text** to `0.00`: the grey hint shown while it's empty.
5. Set **input-type** to `decimal`. On phones and tablets, that brings up the number keyboard.
6. Set **horizontal-stretch** to `1`, so the field takes the rest of the row.

If a drop lands in the wrong place, drag the element's row in **Objects** to where it belongs: dropped onto a layout, it goes inside it; onto another element, after it.

## 5. The tip

1. Drag another **HorizontalBox** onto the form, below the bill row. Name it `tip_row`.
2. Into it: a **Text** with **text** `Tip`, **width** `90px`, **vertical-alignment** `center`.
3. Then a **Slider**. Name it `tip`. Set **minimum** to `0`, **maximum** to `30` and **value** to `15`: tips from 0 to 30 %, starting at 15. Set **horizontal-stretch** to `1`.
4. Then a **Text** to show the tip. Name it `tip_label`. Set **text** to `15%`, **width** to `44px`, **horizontal-alignment** to `right`, **vertical-alignment** to `center`.

## 6. The people

1. A third **HorizontalBox**, named `people_row`.
2. Into it: a **Text**, `People`, `90px` wide, centred vertically, as before.
3. Then a **SpinBox**, named `people`, with **minimum** `1`, **maximum** `50`, **value** `2` and **horizontal-stretch** `1`.

![The three inputs](../img/walkthroughs/tip-splitter/06-inputs.png)

## 7. The result

The answer goes on a soft green card.

1. Drag a **Rectangle** (under *Containers*) onto the form, below the people row. Name it `card`.
2. Set its **background** to `#ecfdf5`, **border-radius** to `12px`, **border-width** to `1px`, **border-color** to `#a7f3d0` and **height** to `150px`. The colour fields take a colour code, or open the picker with the swatch beside them.
3. Drag a **VerticalBox** into the card, and set its **alignment** to `center`, so what's in it sits in the middle.
4. Into that VerticalBox, three **Text**s:

| Name | text | Also set |
|---|---|---|
| (none) | `Each person pays` | **color** `#065f46`, **horizontal-alignment** `center` |
| `each` | `0.00` | **font-size** `40px`, **font-weight** `700`, **color** `#064e3b`, **horizontal-alignment** `center` |
| `summary` | `Tip 0.00 · Total 0.00` | **color** `#047857`, **horizontal-alignment** `center` |

## 8. A button to start again

1. Drag a **Button** onto the form, below the card. Name it `reset`.
2. Set its **text** to `Start again`.
3. Save (<kbd>⌘S</kbd> on macOS, <kbd>Ctrl+S</kbd> elsewhere).

![The finished design](../img/walkthroughs/tip-splitter/08-designed.png)

Press **Source** over the canvas to see the `.slint` text the designer has written, and **Design** to come back. You can edit either: they stay in step.

## 9. Let Rust read and write the window

Rust needs to read the bill, the tip and the people, and to write the answer. For each of these, select the element and click **Use from code** (the `<>` button) beside the property:

| Element | Property | What Rust gets |
|---|---|---|
| `bill` | **text** | `ui.get_bill_text()`, `ui.set_bill_text(…)` |
| `tip` | **value** | `ui.get_tip_value()`, `ui.set_tip_value(…)` |
| `people` | **value** | `ui.get_people_value()`, `ui.set_people_value(…)` |
| `tip_label` | **text** | `ui.set_tip_label_text(…)` |
| `each` | **text** | `ui.set_each_text(…)` |
| `summary` | **text** | `ui.set_summary_text(…)` |

![Use from code beside a property](../img/walkthroughs/tip-splitter/09-use-from-code.png)

Each click adds one line to the window, such as `in-out property <string> bill_text <=> bill.text;`. The window's property and the field's text are then the same thing: set one and the other changes.

## 10. Wire the events

Something should happen when the bill, the tip or the people change, and when **Start again** is pressed.

1. Select `bill`. In the inspector's **Events**, click the arrow beside **edited**.
2. Select `tip` and click the arrow beside **changed**.
3. Select `people` and click the arrow beside **edited**.
4. Double-click the **Start again** button on the canvas: a double-click wires an element's main event, here **clicked**.

Each time, PeroxIDE adds a callback to the window (`bill_edited`, `tip_changed`, `people_edited`, `reset_clicked`), connects the event to it, and writes an empty Rust method for it in `src/main.rs`, which it opens:

![The four handler methods, written by the designer](../img/walkthroughs/tip-splitter/10-handlers.png)

```rust
impl MainWindowHandlers for App {
    fn bill_edited(&mut self, ui: &MainWindow, text: slint::SharedString) {

    }

    fn tip_changed(&mut self, ui: &MainWindow, value: f32) {

    }

    fn people_edited(&mut self, ui: &MainWindow, value: i32) {

    }

    fn reset_clicked(&mut self, ui: &MainWindow) {

    }
}
```

Each method gets `ui`, the window, and what the event passes: the new text, the slider's value, the number of people.

## 11. Write the code

All three inputs lead to the same thing: work the numbers out again. So write that once, as a method of `App`, and call it from each handler.

1. Under `struct App;`, add a function that reads a number the way people type it (with a dot or a comma, or nothing at all):

```rust
/// A number as people type it: `42`, `42.50` or `42,50`; nothing typed is 0.
fn amount(text: &str) -> Option<f64> {
    let t = text.trim().replace(',', ".");
    if t.is_empty() {
        return Some(0.0);
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}
```

2. Under it, the method that does the work and shows the answer:

```rust
impl App {
    /// Works everything out from what's in the window, and shows it.
    fn update(&self, ui: &MainWindow) {
        let tip_percent = ui.get_tip_value().round();
        ui.set_tip_label_text(format!("{tip_percent}%").into());
        let Some(bill) = amount(&ui.get_bill_text()) else {
            ui.set_each_text("–".into());
            ui.set_summary_text("That isn't a number".into());
            return;
        };
        let people = ui.get_people_value().max(1) as f64;
        let tip = bill * tip_percent as f64 / 100.0;
        let total = bill + tip;
        ui.set_each_text(format!("{:.2}", total / people).into());
        ui.set_summary_text(format!("Tip {tip:.2} · Total {total:.2}").into());
    }
}
```

As you type `ui.get_`, the editor lists everything the window has; pick `get_tip_value` and press <kbd>Tab</kbd>. `.into()` turns a Rust `String` into the `SharedString` Slint uses for text.

3. Fill in the four handlers:

```rust
impl MainWindowHandlers for App {
    fn bill_edited(&mut self, ui: &MainWindow, _text: SharedString) {
        self.update(ui);
    }

    fn tip_changed(&mut self, ui: &MainWindow, _value: f32) {
        self.update(ui);
    }

    fn people_edited(&mut self, ui: &MainWindow, _value: i32) {
        self.update(ui);
    }

    fn reset_clicked(&mut self, ui: &MainWindow) {
        ui.set_bill_text("".into());
        ui.set_tip_value(15.0);
        ui.set_people_value(2);
        self.update(ui);
    }
}
```

The parameters start with `_` because `update` reads the window itself; the underscore tells Rust they're unused on purpose. Change the `use` line at the top to bring in `SharedString`:

```rust
use slint::{ComponentHandle, SharedString};
```

4. Show the answer as soon as the window opens: in `main`, call `update` before `connect`:

```rust
fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    App.update(&ui);
    ui.connect(App);
    ui.run()
}
```

![The code](../img/walkthroughs/tip-splitter/11-code.png)

## 12. Run it

Press **Run** (<kbd>⌘R</kbd> or <kbd>Ctrl+R</kbd>). The first build takes a minute while the libraries compile; after that, a second or two. Type `84.20` as the bill: each person pays 48.41. Move the slider, change the people, and press **Start again**.

If something's wrong, the **Problems** panel under the editor lists it with its line; click it to go there.

## 13. Test the arithmetic

The part most worth testing is `amount`: what people type is unpredictable. At the end of `main.rs`, add:

```rust
#[cfg(test)]
mod tests {
    use super::amount;

    #[test]
    fn amounts_as_people_type_them() {
        assert_eq!(amount("42"), Some(42.0));
        assert_eq!(amount(" 42,50 "), Some(42.5));
        assert_eq!(amount(""), Some(0.0));
        assert_eq!(amount("forty"), None);
        assert_eq!(amount("-3"), None);
    }
}
```

Press **Test** in the toolbar. The **Test Explorer** shows the test passing.

## Where to go from here

- Round each share up to the nearest 0.50, so nobody pays odd cents: `(total / people * 2.0).ceil() / 2.0`.
- Remember the last tip between runs: keep it in a file in [`perox_ui::data_dir`](../api/index.md#data_dir).
- Make it narrow-screen friendly: see [Responsive apps](../guide/responsive.md).
- Next walkthrough: [Reading List](reading-list.md), a list you add to, saved between runs.
