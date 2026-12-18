// The speed suite in a shell: `phai-js bench/suite.js bench/run.js` (any shell with print()).
var r = runBenches(3);
for (var i = 0; i < r.length; i++) print(r[i][0] + "\t" + r[i][1] + " ms\t" + r[i][2]);
