# The look of the owner's page

How everything on the owner's page looks. The values behind these rules (the colours, the sizes, the heights) and the parts they are built into are kept with the page's code.

### principle dense-page
Spacing follows one small grid, and the bar, a view's line, a row and a control each have one fixed, small height.
Why: The owner reads many works and many blocks at once, and every row spent on chrome is a row of content lost (principle room-goes-to-content).

### principle full-width
Content takes the full width of the window: no centred column, and no cards round what is already in a table.
Why: A centred column or a card round a table takes width from the chart and the table, which then cut or drop columns they need (principle room-goes-to-content).

### principle few-sizes-two-weights
Text has four sizes and two weights, and no others: one size for labels and tags, one for secondary words and everything in monospace, one for body text, and one, semibold, for the title of the page and of a panel. Numbers are tabular.
Why: Many sizes and weights close to each other give no order to read and look like mistakes; a few sizes far enough apart read as an order at a glance.

### principle monospace-for-names-and-values
Ids, the names of blocks, values and versions are in monospace.
Why: They are what the owner types and compares letter by letter, and in a proportional font look-alike characters (l, 1, I; 0, O) are misread and a name is typed wrong.

### principle colour-only-for-state
A colour marks a state or a mark, never decoration. A mark or a tag takes the colour itself, small text its darker step, and a fill its tint.
Why: A colour used for decoration is read as a state, and one colour with two meanings is read as the wrong one: a colour always means one thing (principle scarce-emphasis).

### principle quiet-motion
Under the pointer, what can be pressed is filled with the accent's tint and a row of a list is a step darker, quickly; nothing on the page moves for looks.
Why: Motion is kept for what the owner did and for what really changed (principle owner-keeps-their-place); a step darker was too faint to show which button the pointer is on.

### principle focus-always-shows
Whatever holds the keyboard's focus shows it by an outline in the accent.
Why: With no sign of where the focus is, a keyboard user presses and types into something they cannot see, so the page cannot be used with the keyboard.

### principle widths-are-the-owners
An edge that divides two parts drags, shows under the pointer that it does, keeps its width in the browser, and goes back to the width the page works out on a double click.
Why: A width fixed by the page cuts a long name or value, with no way to read it in full except to leave the place; with the edge dragged, cut words can be read in full where they stand.

### principle say-a-thing-once
What belongs to the whole view is said in the view's line, or in a band of the chart's own rows, and a panel says only what differs from it. The view's line may also name a thing a band draws, as the same way into its panel on every chart of the view.
Why: Each thing has one place and is shown there once (Article 8); said on each cell's panel, what holds alike for every cell is shown once for each cell. A name on the line is a way in to that one place, not a second showing of the thing.

### principle links-in-the-link-colour
A link is in the link colour wherever it stands, in small text and among a row of facts as well, and is never muted.
Why: A link is known by its colour, and a muted link among facts cannot be told from them.

### principle one-line-cells
A cell of a table stays on one line, cut at the edge of its column and shown whole on pointing at it.
Why: A table is read across many rows at once, and rows that wrap slow the reading.

### principle no-raw-values-in-styles
A style of the page writes no raw value of a colour, a size or a space: it uses the look's named values, and the checks a change passes before it merges hold it to that. A media condition cannot read a named value, so its breakpoints are listed in the check, each with its reason.
Why: A raw value written into one style drifts from the look's and the next change copies it, so the look is no longer one; held to named values, no change goes round it. A breakpoint cannot be named, so each is listed with its reason, and a new one turns the check red until it is listed on purpose.

### principle an-agents-heading-is-small
A heading in what an agent wrote, of whatever level, is drawn as a small heading.
Why: An agent's heading drawn large would stand above the page's own and be read as part of the page's structure.

### principle marks-are-drawn-not-typed
A mark is a drawn sign, never a character such as a tick, a triangle or a circle.
Why: A character's size and weight follow the font around it, so the same mark would differ from one text to the next.
