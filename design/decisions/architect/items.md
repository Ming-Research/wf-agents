# The architect's items

How the architect arranges the items: the tree they make, their dependencies, their size and how they are joined, what becomes an item, how one is written and which starts first.

### decision a-parent-delivers-one-thing
From the top down, items are related by dependency, never by class: a parent waits for its children and delivers one thing; more than `items.children_warn` open side by side are wrongly arranged.
- rejected: an agent proposed parents that name a class of work, such as a part of the code; the owner rejected it, because a parent waits for its children, so it must deliver one thing of its own.
- replaced: Gathering more than ten parallel dependencies of an item under intermediate items was on main; the owner changed it, because what matters is that items are arranged sensibly in layers of deliver items, not crammed together, and more than ten only shows that something is wrong.

### decision a-dependency-is-a-use-of-its-result
An item depends on another only when it uses the other's result; two works touching the same code are not a dependency, only a reason not to start them side by side.
- rejected: an agent proposed that, of two works changing the same code, the one that fewer items wait for depend on the other; the owner rejected it, because whether one depends on another is a matter of logic, not of code.

### decision every-merge-is-an-item
Every piece of work that ends in a merge or in a conclusion is an item and waits nowhere else, and work seen outside the items, such as an open pull request, is given an item that continues it.
- rejected: an agent proposed saying that pull requests the owner and the assistant work on by hand do not count as work outside the items; the owner rejected it, because that will not keep happening, and the architect can say so when it comes across one.
