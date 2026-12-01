| work | at | failed | flaky | widest level of the others | levels of the others |
|---|---|---|---|---|---|
| 28 | 1377 | 6 | 0 | package | file 4, package 1, unit 1 |
| 55 | 908 | 5 | 0 | file | file 5 |
| 56 | 487 | 1 | 0 | module | module 1 |
| 60 | 409 | 1 | 0 | module | module 1 |
| 63 | 636 | 4 | 0 | unit | unit 4 |
| 76 | 904 | 2 | 0 | module | file 1, module 1 |
| 88 | 414 | 5 | 0 | unit | unit 5 |
| 88 | 463 | 2 | 2 | only flaky |  |
| 89 | 910 | 1 | 0 | package | package 1 |
| 90 | 759 | 1 | 0 | file | file 1 |
| 104 | 513 | 2 | 0 | deps | deps 1, module 1 |
| 354 | 1063 | 2 | 0 | file | file 2 |
| 362 | 222 | 1 | 0 | package | package 1 |
| 363 | 764 | 3 | 0 | deps | deps 2, package 1 |
| 363 | 943 | 1 | 0 | file | file 1 |
| 363 | 958 | 1 | 0 | file | file 1 |
| 370 | 552 | 1 | 0 | unit | unit 1 |
| 374 | 704 | 1 | 0 | unit | unit 1 |
| 376 | 1142 | 2 | 2 | only flaky |  |
| 377 | 843 | 3 | 0 | package | package 1, unit 2 |
| 377 | 848 | 4 | 1 | package | package 1, unit 2 |
| 377 | 1174 | 1 | 1 | only flaky |  |
| 387 | 891 | 2 | 1 | file | file 1 |
| 387 | 943 | 1 | 1 | only flaky |  |
| 387 | 999 | 1 | 1 | only flaky |  |
| 387 | 1007 | 2 | 2 | only flaky |  |
| 389 | 1428 | 1 | 0 | package | package 1 |
| 389 | 1435 | 1 | 0 | package | package 1 |
| 411 | 665 | 1 | 1 | only flaky |  |
| 422 | 535 | 1 | 1 | only flaky |  |
| 430 | 396 | 1 | 1 | only flaky |  |
| 530 | 390 | 2 | 2 | only flaky |  |
| 553 | 1217 | 2 | 1 | file | file 1 |
| 553 | 1285 | 1 | 1 | only flaky |  |
| 554 | 849 | 2 | 1 | module | module 1 |
| 558 | 490 | 1 | 0 | unit | unit 1 |
| 560 | 361 | 2 | 0 | module | module 2 |
| 560 | 410 | 1 | 1 | only flaky |  |
| 562 | 201 | 1 | 0 | none | none (new) 1 |
| 563 | 453 | 1 | 1 | only flaky |  |
| 567 | 318 | 2 | 0 | deps | deps 1, package 1 |
| 570 | 172 | 19 | 0 | unit | file 10, unit 9 |
| 572 | 1332 | 5 | 0 | unit | file 3, file (new) 1, unit 1 |
| 572 | 1386 | 2 | 0 | unit | file (new) 1, unit 1 |
| 572 | 1439 | 2 | 2 | only flaky |  |
| 573 | 656 | 1 | 0 | file | file (new) 1 |
| 575 | 605 | 1 | 1 | only flaky |  |
| 576 | 1081 | 24 | 0 | deps | deps 6, module 1, package 11, unit 6 |
| 590 | 123 | 2 | 2 | only flaky |  |
| 600 | 310 | 2 | 2 | only flaky |  |
| 601 | 145 | 4 | 0 | module | module 3, module (new) 1 |
| 607 | 374 | 1 | 1 | only flaky |  |
| 609 | 633 | 2 | 1 | deps | deps 1 |
| 618 | 258 | 1 | 0 | deps | deps 1 |
| 622 | 543 | 58 | 0 | unit | unit 58 |

Checks with a failed test: 55; with only flaky ones: 18.
- up to `file`: 8 of 37 checks caught whole, in 7 works
- up to `module`: 14 of 37 checks caught whole, in 13 works
- up to `unit`: 23 of 37 checks caught whole, in 21 works
- up to `package`: 30 of 37 checks caught whole, in 26 works
- up to `deps`: 36 of 37 checks caught whole, in 31 works
- up to `unit`, or the crate reads a path the change touches: 32 of 37 checks caught whole, in 28 works
- up to `package`, or the crate reads a path the change touches: 34 of 37 checks caught whole, in 29 works
- up to `deps`, or the crate reads a path the change touches: 36 of 37 checks caught whole, in 31 works
