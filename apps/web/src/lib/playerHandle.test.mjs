import assert from "node:assert/strict";
import test from "node:test";
import { HANDLE_RE, readPlayerHandle } from "./playerHandle.ts";

test("a pasted profile link gives the username and the site", () => {
  assert.deepEqual(readPlayerHandle("https://lichess.org/@/Dr_Knight/all"), {
    handle: "Dr_Knight",
    platform: "LICHESS",
  });
  assert.deepEqual(
    readPlayerHandle(" www.chess.com/member/club-player?ref=1 "),
    { handle: "club-player", platform: "CHESS_COM" },
  );
  assert.deepEqual(readPlayerHandle("https://www.chess.com/pt-BR/member/ana"), {
    handle: "ana",
    platform: "CHESS_COM",
  });
});

test("a plain username never changes the chosen site", () => {
  assert.deepEqual(readPlayerHandle("@lichess"), {
    handle: "lichess",
    platform: null,
  });
});

test("links to anything but a profile stay invalid instead of guessing", () => {
  for (const raw of [
    "https://lichess.org/abcd1234",
    "https://evil.example/lichess.org/@/x1",
    "https://www.chess.com/game/live/123",
  ]) {
    const read = readPlayerHandle(raw);
    assert.equal(read.platform, null);
    assert.equal(HANDLE_RE.test(read.handle), false);
  }
});
