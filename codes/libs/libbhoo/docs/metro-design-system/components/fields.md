# Text entry and search

Stack a persistent body label, 4 gap, surface field with 2 line border and 12 horizontal padding, then helper or error after 4. Reserve 48 for each trailing action. Use ink text, secondary placeholder and accent caret. A focused field gains an accent boundary. An invalid field keeps the error boundary and associated text under the focus ring.

Maintain committed value, editing buffer, selection, composition and validation revision separately. Accept an external update only under an explicit merge or reset policy. Validate after composition on blur or submit. Associate each async response with its revision. Keep user input on failure. On submit announce the error summary and focus the first invalid field.

| Variant | Contract |
| --- | --- |
| Single line | Enter submits after composition. Scroll horizontally to keep caret visible. Clear retains focus. |
| Multiline | Start at three lines, grow to six then scroll internally. Enter inserts newline. Provide a visible submit command. |
| Password | Mask by default, allow paste, label reveal as a toggle. Remask on blur and never echo secrets in status text. |
| Numeric spin box | Accept localized partial input such as a trailing decimal while editing. Provide separate ± targets and Up/Down steps. Report out-of-range values on commit. |
| Search | Leading search symbol, query, Clear and submit. Preserve query on return. Distinguish no matches from network failure. |
| Autocomplete | After 200 ms idle request suggestions for the current text. Anchor a list below or above. Keep field focus and expose the active option. Arrows preview, Enter accepts, Escape dismisses without replacing text. |

Use the host input method for selection handles, clipboard and text direction. Scroll the active line above the virtual keyboard without moving the label offscreen when possible.

**Check** pasting long text, composing a search, clearing before results arrive and retrying an invalid submission without retyping.

## Reference evidence

- **Windows 8.1:** Text & input, Text input, Form layouts, Password boxes, Spell checking, Clipboard commands, Find-in-page, Search (`SearchBox` `200–300 px` flyout, `25` suggestions), Touch keyboard, and Text selection grippers.
- **Companion editions:** WP7 SIP & InputScope, WP7 TextBox/PasswordBox, and Win8 Search charm.
- **Reconciled deltas:** Source 86 p. 344–345 prohibits dynamic height growth while typing and forbids on-canvas search boxes when Search charm suffices, whereas Windows 8.1 introduced in-app `SearchBox`; Bhoo adopts on-canvas `Search`, 3–6 line auto-growing multiline fields, and remasking passwords on blur.
