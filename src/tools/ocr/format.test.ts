import { describe, expect, it } from "vitest";

import { formatElapsed } from "./format";

describe("formatElapsed", () => {
  it("一分钟以内算到 0.1 秒，再往上按分秒", () => {
    expect(formatElapsed(0)).toBe("0.0s");
    expect(formatElapsed(12_340)).toBe("12.3s");
    expect(formatElapsed(59_950)).toBe("60.0s");
    expect(formatElapsed(65_000)).toBe("1:05");
    expect(formatElapsed(600_000)).toBe("10:00");
  });
});
