import assert from "node:assert/strict";
import { test } from "node:test";
import { afterUpdate } from "../src/lib/changelog.ts";

const general = { showChangelog: true, lastSeenVersion: "1.2.1", friendsIntroDone: false };

test("people updating get the introduction to friends once, then the changelog", () => {
  assert.equal(afterUpdate(general, true), "friends");
  assert.equal(afterUpdate({ ...general, friendsIntroDone: true }, true), "changelog");
});

test("new installs don't get the introduction", () => {
  assert.equal(afterUpdate({ ...general, lastSeenVersion: "" }, true), "changelog");
});

test("nothing opens for people who turned the changelog off, or without entries", () => {
  assert.equal(afterUpdate({ ...general, showChangelog: false }, true), null);
  assert.equal(afterUpdate({ ...general, friendsIntroDone: true }, false), null);
});
