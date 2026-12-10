import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const directory = process.argv[2];
const text = new TextDecoder("utf-8", { fatal: true });
let store;
let schema;
let sequence = 0;
let state;
const orderEdits = [];
const transitions = [];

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
    const start = offset + 28;
    assert(start <= data.length);
    const size = data.readUInt32LE(offset);
    assert.equal(data.readUInt32LE(offset + 16), (~size) >>> 0);
    const end = start + size;
    assert(end <= data.length);
    const payload = data.subarray(start, end);
    const crc = crc32c([data.subarray(offset, offset + 4), data.subarray(offset + 8, offset + 16), data.subarray(offset + 20, offset + 28), payload]);
    assert.equal(crc, data.readUInt32LE(offset + 4));
    yield [data.readBigUInt64LE(offset + 8), JSON.parse(text.decode(payload)), data.readBigUInt64LE(offset + 20)];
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
    else if ("order" in change) block.order = [...change.order];
    else if ("edits" in change) {
      block.order ??= [];
      for (const { id, ...edit } of change.edits) {
        assert.equal(Object.keys(edit).length, 1);
        const from = block.order.indexOf(id);
        if (edit.append === true) {
          assert.equal(from, -1);
          block.order.push(id);
        } else {
          assert(from >= 0);
          block.order.splice(from, 1);
          if ("before" in edit) {
            const to = edit.before === null ? block.order.length : block.order.indexOf(edit.before);
            assert(to >= 0);
            block.order.splice(to, 0, id);
          } else {
            assert.equal(edit.remove, true);
          }
        }
      }
    } else if ("id" in change) {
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
  const [number, header, headerSynced] = frames.next().value;
  assert.equal(number, BigInt(file.split("-")[1]));
  assert.equal(header.version, 6);
  assert.equal(headerSynced, header.kind === "snapshot" ? number : number - 1n);
  store ??= header.store;
  assert.equal(header.store, store);
  const previous = schema;
  schema = header.schema;
  let synced = headerSynced;
  for (const [number, frame, frameSynced] of frames) {
    if (header.kind === "snapshot") {
      assert.equal(number, BigInt(sequence));
      assert.equal(frameSynced, number);
      reset();
      apply(frame.state);
    } else {
      assert.equal(number, BigInt(++sequence));
      assert(frameSynced >= synced && frameSynced < number);
      synced = frameSynced;
      if ("checkpoint" in frame) {
        assert(!("changes" in frame));
        reset();
        apply(frame.checkpoint);
        transitions.push({ sequence, checkpoint: frame.checkpoint });
      } else {
        if (!previous) reset();
        apply(frame.changes);
        const edits = frame.changes.filter(change => "edits" in change);
        if (edits.length) orderEdits.push({ sequence, orderEdits: edits });
      }
    }
  }
}

for (const block of Object.values(state)) {
  if (block.order) assert.deepEqual([...block.order].sort(), Object.keys(block.rows ?? {}).sort());
}
const output = { sequence, state, orderEdits, transitions };
assert.deepEqual(output, JSON.parse(readFileSync(join(directory, "expected.json"), "utf8")));
console.log(JSON.stringify(output));
