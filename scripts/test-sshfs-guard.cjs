'use strict';
const assert = require('node:assert/strict');
const { createGuard } = require('./sshfs-transport');

function word(n) {
    const bytes = Buffer.alloc(4);
    bytes.writeUInt32BE(n);
    return bytes;
}

function frame(type, id, ...fields) {
    const body = Buffer.concat([Buffer.from([type]), word(id), ...fields]);
    return Buffer.concat([word(body.length), body]);
}

const handle = Buffer.concat([word(1), Buffer.from('x')]);
const read = frame(5, 1, handle, word(0), word(0), word(4));
const status = (id, result = 0) => frame(101, id, word(result), word(0), word(0));

function session() {
    let time = 0;
    const guard = createGuard({now: () => time});
    guard.observeInput(frame(1, 3));
    guard.observeOutput(frame(2, 3));
    guard.observeInput(read);
    time = 44999;
    assert.equal(guard.shouldReconnect(), false);
    time++;
    assert.equal(guard.shouldReconnect(), true);
    return guard;
}

for (const direction of ['observeInput', 'observeOutput']) {
    const guard = session();
    const packet = direction === 'observeInput' ? frame(17, 2, handle) : status(1, 1);
    guard[direction](packet.subarray(0, 2));
    assert.equal(guard.shouldReconnect(), false);
    guard[direction](packet.subarray(2));
    assert.equal(guard.shouldReconnect(), direction === 'observeInput');
}

for (const result of [0, 4]) {
    const guard = session();
    guard.observeInput(frame(3, 2, handle, word(2), word(0)));
    assert.equal(guard.shouldReconnect(), false);
    guard.observeOutput(frame(102, 2, handle));
    assert.equal(guard.shouldReconnect(), false);
    guard.observeInput(Buffer.concat([frame(6, 3, handle, word(0), word(0), handle), frame(4, 4, handle)]));
    guard.observeOutput(status(4));
    assert.equal(guard.shouldReconnect(), false);
    guard.observeOutput(status(3, result));
    assert.equal(guard.shouldReconnect(), result === 0);
}

for (const packet of [frame(200, 2, handle), frame(17, 1, handle), word(0xffffffff)]) {
    const guard = session();
    guard.observeInput(packet);
    assert.equal(guard.shouldReconnect(), false);
}
console.log('PASS SFTP deadlines, partial frames, writers and ambiguous requests');
