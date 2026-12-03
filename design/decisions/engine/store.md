# The store

Where the records of the works are kept, and how the store's tables change.

### decision tables-only-added-to
Rows are only added to the tables the deciding code is given, each row in its place in the order of what happened; there is no general store of events beside them.
- replaced: Tables whose rows each transaction set to the current state, with a record of the changes beside them, was on main; the owner changed it, because the deciding code is given a work's records as they were at one moment, and tables that are only added to give that with no copy kept.
- rejected: an agent proposed a log of every event that is only added to, with snapshots now and then and the current state in memory; the owner rejected it, because the SQL would take a detour for nothing, when one transaction gives the state, its acts and its history together.

### decision migrations-are-found-by-name-and-the-store-records-which-were-done
The build lists `db/migrations` by name and the store records each migration done by name, does the missing ones in name order and refuses an unknown name.
- replaced: A hand-written list of migrations and a version number, a migration taken by its number, was on main; the owner changed it, because two works that each add one took the same number and the one merged second had to renumber, merge main and run CI again.
