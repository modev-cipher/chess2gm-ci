/* Research-only companion to the Rust probe; demonstrates the JSON integer boundary. */
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const input = process.argv[2] || path.resolve(__dirname, '../probe-result.json');
const result = JSON.parse(fs.readFileSync(input, 'utf8'));
const expected = 9007199254740993n;
const parsed = JSON.parse(result.largeIntegerJson).total;
assert.notEqual(BigInt(parsed), expected, 'Expected demonstration of unsafe JSON number precision');
result.jsLargeIntegerProbe = {
  wire: result.largeIntegerJson,
  parsedAsNumber: String(parsed),
  expected: String(expected),
  precisionLost: BigInt(parsed) !== expected,
};
fs.writeFileSync(input, JSON.stringify(result, null, 2) + '\n');
console.log(JSON.stringify(result.jsLargeIntegerProbe));
