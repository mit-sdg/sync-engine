import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const directory = process.argv[2];
const text = new TextDecoder("utf-8", { fatal: true });
let store;
let schema;
let sequence = 0;
let state;

function crc32c(parts) {
  let crc = 0xffffffff;
  for (const part of parts) {
    for (const byte of part) {
      crc ^= byte;
      for (let bit = 0; bit < 8; bit++) {
        crc = (crc >>> 1) ^ ((crc & 1) ? 0x82f63b78 : 0);
      }
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function* read(file) {
  const data = readFileSync(join(directory, file));
  for (let offset = 0; offset < data.length;) {
    const start = offset + 20;
    assert(start <= data.length);
    const size = data.readUInt32LE(offset);
    assert.equal(data.readUInt32LE(offset + 16), (~size) >>> 0);
    const end = start + size;
    assert(end <= data.length);
    const payload = data.subarray(start, end);
    const crc = crc32c([data.subarray(offset, offset + 4), data.subarray(offset + 8, offset + 16), payload]);
    assert.equal(crc, data.readUInt32LE(offset + 4));
    yield [data.readBigUInt64LE(offset + 8), JSON.parse(text.decode(payload))];
    offset = end;
  }
}

function reset() {
  state = Object.fromEntries(schema.blocks.map(({ name, kind }) =>
    [name, kind[0].startsWith("singleton") ? { singleton: false } : {}]));
}

function apply(changes) {
  for (const change of changes) {
    const block = state[change.block];
    assert(block);
    if ("counter" in change) block.counter = change.counter;
    else if ("order" in change) block.order = change.order;
    else if ("id" in change) {
      block.rows ??= {};
      if ("value" in change) block.rows[change.id] = change.value;
      else delete block.rows[change.id];
    } else {
      assert.equal(change.singleton, true);
      block.singleton = "value" in change;
      if (block.singleton) block.value = change.value;
      else delete block.value;
    }
  }
}

for (const file of ["log-1", "snap-1", "log-2"]) {
  const frames = read(file);
  const [number, header] = frames.next().value;
  assert.equal(number, BigInt(file.split("-")[1]));
  assert.equal(header.version, 2);
  store ??= header.store;
  assert.equal(header.store, store);
  const previous = schema;
  schema = header.schema;
  for (const [number, frame] of frames) {
    if (header.kind === "snapshot") {
      assert.equal(number, BigInt(sequence));
      reset();
      apply(frame.state);
    } else {
      assert.equal(number, BigInt(++sequence));
      if (!previous || frame.checkpoint) reset();
      apply(frame.checkpoint ?? frame.changes);
    }
  }
}

const output = { sequence, state };
assert.deepEqual(output, JSON.parse(readFileSync(join(directory, "expected.json"), "utf8")));
console.log(JSON.stringify(output));
