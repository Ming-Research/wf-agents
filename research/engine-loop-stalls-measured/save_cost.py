"""What taking a full run of 9,360 tests costs the store at its installed size, by part (engine-loop-stalls-measured.md)."""
import os, random, sqlite3, time
random.seed(1)
NAMES, RUNS, TESTS = 22792, 655, 9360
PATH = "save_cost.db"
names = [(f"unit-number-{i % 60:03}", f"module_{i % 97:02}::tests::{'what_the_test_shows_in_words_as_long_as_ours':0>60}_{i:05}") for i in range(NAMES)]
db = sqlite3.connect(PATH, isolation_level=None, cached_statements=200)
print("sqlite", sqlite3.sqlite_version)
db.executescript("""
PRAGMA journal_mode = wal; PRAGMA foreign_keys = ON;
CREATE TABLE tests_ever_reported (test INTEGER PRIMARY KEY, unit TEXT NOT NULL, name TEXT NOT NULL, UNIQUE (unit, name));
CREATE TABLE machines (machine INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
CREATE TABLE timed (reading INTEGER PRIMARY KEY, work INTEGER NOT NULL, at INTEGER NOT NULL, UNIQUE (work, at));
CREATE TABLE timed_tests (work INTEGER NOT NULL, at INTEGER NOT NULL, test INTEGER NOT NULL REFERENCES tests_ever_reported (test),
 passed INTEGER NOT NULL, millis INTEGER, machine INTEGER REFERENCES machines (machine),
 over_line INTEGER NOT NULL DEFAULT 0 CHECK (over_line IN (0, 1)), PRIMARY KEY (work, at, test), FOREIGN KEY (work, at) REFERENCES timed (work, at));
INSERT INTO machines (name) VALUES ('github');
""")
db.execute("BEGIN")
db.executemany("INSERT INTO tests_ever_reported (unit, name) VALUES (?, ?)", random.sample(names, NAMES))
ids = {(u, n): t for t, u, n in db.execute("SELECT test, unit, name FROM tests_ever_reported")}
def of_run(r):
    low = (NAMES - TESTS - 1500) * min(r, RUNS) // RUNS
    return random.sample(names[low:low + TESTS + 1500], TESTS)
for r in range(RUNS):
    db.execute("INSERT INTO timed (work, at) VALUES (?, 500)", (r,))
    db.executemany("INSERT INTO timed_tests (work, at, test, passed, millis, machine) VALUES (?, 500, ?, 1, ?, 1)", [(r, ids[k], random.randrange(2000)) for k in of_run(r)])
db.execute("COMMIT")
INDEX = "CREATE INDEX timed_tests_by_test ON timed_tests (test, work, at)"
db.execute(INDEX)
db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
print("ROWS", db.execute("SELECT count(*) FROM timed_tests").fetchone()[0], "FILE", os.path.getsize(PATH) >> 20, "MiB")
nxt = [100000]
def save(by_id, order):
    w = nxt[0]; nxt[0] += 1
    tests = of_run(RUNS)
    if order: tests.sort(key=ids.get)
    ex = db.execute
    a = time.perf_counter()
    ex("BEGIN IMMEDIATE")
    ex("INSERT INTO timed (work, at) VALUES (?, 500)", (w,))
    for k in tests:
        if by_id:
            ex("INSERT OR IGNORE INTO timed_tests (work, at, test, passed, millis, machine, over_line) VALUES (?, 500, ?, 1, 5, 1, 0)", (w, ids[k]))
        else:
            ex("INSERT OR IGNORE INTO tests_ever_reported (unit, name) VALUES (?1, ?2)", k)
            ex("INSERT OR IGNORE INTO machines (name) VALUES (?1)", ("github",))
            ex("INSERT OR IGNORE INTO timed_tests (work, at, test, passed, millis, machine, over_line) VALUES (?1, 500, "
               "(SELECT test FROM tests_ever_reported WHERE unit = ?2 AND name = ?3), 1, 5, (SELECT machine FROM machines WHERE name = ?4), 0)", (w, *k, "github"))
    b = time.perf_counter()
    ex("COMMIT")
    return (b - a) * 1e3, (time.perf_counter() - b) * 1e3
def variant(what, by_id=False, order=False, cache=-2000, auto=1000):
    db.execute(f"PRAGMA cache_size = {cache}"); db.execute(f"PRAGMA wal_autocheckpoint = {auto}")
    rows = [save(by_id, order) for _ in range(7)]
    wal = os.path.getsize(PATH + "-wal") >> 20
    c = time.perf_counter(); db.execute("PRAGMA wal_checkpoint(TRUNCATE)"); c = (time.perf_counter() - c) * 1e3
    rows.sort(key=sum); m = rows[3]
    print(f"SAVE {what}: median {sum(m):.0f} ms (statements {m[0]:.0f}, commit {m[1]:.0f}; least {sum(rows[0]):.0f}, most {sum(rows[-1]):.0f}); wal {wal} MiB, checkpoint after {c:.0f} ms")
for turn in (1, 2):
    print("TURN", turn)
    variant("as on main")
    variant("as on main, 64 MiB page cache", cache=-65536)
    variant("ids known", by_id=True)
    variant("ids known, in the order of ids", by_id=True, order=True)
    variant("ids known, ordered, 64 MiB page cache", by_id=True, order=True, cache=-65536)
    variant("as on main, no checkpoint at commit", auto=0)
    variant("ids known, ordered, 64 MiB, no checkpoint at commit", by_id=True, order=True, cache=-65536, auto=0)
db.execute("DROP INDEX timed_tests_by_test"); db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
variant("as on main, without the index by test")
variant("ids known, ordered, without the index by test", by_id=True, order=True)
