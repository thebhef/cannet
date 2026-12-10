// Connect refuses only a project with no buses, and names what's
// actually missing — a bus, not a binding. A bus with no binding row
// reads as one set to no interface and connects as unbound (ADR 0023),
// so bindings are no input here; `App.unboundBus.dom.test.tsx`
// covers the connect with each kind of bus.

import { describe, expect, it } from "vitest";

import { noBusError } from "./connectionStates";
import type { Bus } from "./types";

const CHASSIS: Bus = { id: "b1", name: "Chassis" };
const BODY: Bus = { id: "b2", name: "Body" };

describe("noBusError", () => {
  it("names the missing bus, not a binding, when the project has none", () => {
    const message = noBusError([]);
    expect(message).not.toBeNull();
    expect(message).toMatch(/bus/i);
    expect(message).not.toMatch(/binding/i);
  });

  it("passes any project with a bus, whatever its bindings", () => {
    expect(noBusError([CHASSIS])).toBeNull();
    expect(noBusError([CHASSIS, BODY])).toBeNull();
  });
});
