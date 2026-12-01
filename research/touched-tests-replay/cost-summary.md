80 merges on main.

| level | merges that run nothing | tests, median | serial s, median | serial s, 90th | serial s, most | merges over 600 s |
|---|---|---|---|---|---|---|
| file | 9 | 134 | 19.8 | 170.6 | 451.2 | 0 |
| module | 5 | 676 | 192.2 | 515.9 | 753.4 | 2 |
| unit | 5 | 1049 | 199.3 | 676.0 | 917.0 | 8 |
| package | 5 | 1229 | 280.9 | 872.4 | 985.0 | 16 |
| deps | 5 | 2466 | 586.9 | 969.3 | 985.0 | 39 |
| unit+reads | 2 | 1556 | 262.8 | 773.0 | 973.9 | 29 |
| package+reads | 2 | 2031 | 399.0 | 946.2 | 985.0 | 32 |
| deps+reads | 2 | 3119 | 732.0 | 969.3 | 985.0 | 45 |
