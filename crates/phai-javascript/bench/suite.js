// phai-javascript's speed suite: the same work timed in any engine (`phai-js bench/run.js`, and
// in a browser by bench/index.html), each case timed inside the engine with Date.now().
// The kinds of work pages do most: calls, arithmetic, objects and their properties, arrays,
// strings, closures, JSON, regular expressions, classes, Map and Set.
// Each case returns a checksum, so an engine that skips work is seen.

var BENCHES = [
  ["calls (fib 27)", function () {
    function fib(n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
    return fib(27);
  }],
  ["arithmetic loop", function () {
    var s = 0;
    for (var i = 0; i < 3000000; i++) { s = (s + i * 7) % 1000003; }
    return s;
  }],
  ["object properties", function () {
    var pts = [];
    for (var i = 0; i < 2000; i++) pts.push({ x: i, y: i * 2, z: i % 7 });
    var s = 0;
    for (var r = 0; r < 200; r++) {
      for (var j = 0; j < pts.length; j++) { var p = pts[j]; s += p.x + p.y - p.z; p.z = (p.z + 1) % 7; }
    }
    return s;
  }],
  ["arrays (push, sort)", function () {
    var s = 0;
    for (var r = 0; r < 20; r++) {
      var a = [];
      var seed = r + 1;
      for (var i = 0; i < 20000; i++) { seed = (seed * 1103515245 + 12345) % 2147483648; a.push(seed % 100000); }
      a.sort(function (x, y) { return x - y; });
      s += a[0] + a[a.length >> 1] + a[a.length - 1];
    }
    return s;
  }],
  ["strings (build, split, join)", function () {
    var s = 0;
    for (var r = 0; r < 40; r++) {
      var parts = [];
      for (var i = 0; i < 5000; i++) parts.push("item" + i);
      var text = parts.join(",");
      var back = text.split(",");
      s += back.length + text.length + text.indexOf("item4999") + text.toUpperCase().charCodeAt(r);
    }
    return s;
  }],
  ["closures (map, filter, reduce)", function () {
    var a = [];
    for (var i = 0; i < 10000; i++) a.push(i);
    var s = 0;
    for (var r = 0; r < 50; r++) {
      s += a.map(function (x) { return x * 3; }).filter(function (x) { return x % 2 === 0; }).reduce(function (t, x) { return t + x; }, r);
    }
    return s;
  }],
  ["JSON (stringify, parse)", function () {
    var o = { list: [] };
    for (var i = 0; i < 1000; i++) o.list.push({ id: i, name: "name" + i, tags: ["a", "b", i % 3 === 0 ? "c" : "d"], ok: i % 2 === 0 });
    var s = 0;
    for (var r = 0; r < 30; r++) { var t = JSON.stringify(o); s += JSON.parse(t).list.length + t.length; }
    return s;
  }],
  ["regular expressions", function () {
    var lines = [];
    for (var i = 0; i < 2000; i++) lines.push("user" + i + "@mail" + (i % 13) + ".example.com, 2026-12-" + (10 + i % 18) + " total " + (i * 17 % 1000));
    var re = /^(\w+)@([\w.]+), (\d{4})-(\d\d)-(\d\d) total (\d+)$/;
    var s = 0;
    for (var r = 0; r < 20; r++) {
      for (var j = 0; j < lines.length; j++) { var m = re.exec(lines[j]); s += m[1].length + Number(m[6]); }
      s += lines.join("\n").replace(/\d+/g, "#").length;
    }
    return s;
  }],
  ["classes and methods", function () {
    class Vec { constructor(x, y) { this.x = x; this.y = y; } add(o) { return new Vec(this.x + o.x, this.y + o.y); } dot(o) { return this.x * o.x + this.y * o.y; } }
    class Body extends Vec { constructor(x, y, m) { super(x, y); this.m = m; } weight() { return this.m * this.dot(this); } }
    var s = 0, acc = new Vec(0, 0);
    for (var i = 0; i < 300000; i++) { var b = new Body(i % 10, i % 7, 2); acc = acc.add(b); s += b.weight(); }
    return s + acc.x + acc.y;
  }],
  ["Map and Set", function () {
    var s = 0;
    for (var r = 0; r < 10; r++) {
      var m = new Map(), set = new Set();
      for (var i = 0; i < 20000; i++) { m.set("k" + i, i); set.add(i % 5000); }
      for (var j = 0; j < 20000; j++) s += m.get("k" + j) + (set.has(j) ? 1 : 0);
      s += m.size + set.size;
    }
    return s;
  }],
];

// Runs every case `rounds` times; gives [[name, best ms, checksum], ...].
function runBenches(rounds) {
  var out = [];
  for (var k = 0; k < BENCHES.length; k++) {
    var best = Infinity, sum;
    for (var r = 0; r < rounds; r++) {
      var t0 = Date.now();
      sum = BENCHES[k][1]();
      var t = Date.now() - t0;
      if (t < best) best = t;
    }
    out.push([BENCHES[k][0], best, sum]);
  }
  return out;
}
