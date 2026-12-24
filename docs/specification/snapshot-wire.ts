/** Deliberately restricted snapshot protocol, not a claim to implement RFC 8785. */
export const SNAPSHOT_PREFIX = "chess2gm.snapshot.v2\n";
const encoder = new TextEncoder();
function scalarString(value: string): string {
  for (let i = 0; i < value.length; i++) {
    const code = value.charCodeAt(i);
    if (code >= 0xd800 && code <= 0xdbff) {
      const next = value.charCodeAt(++i);
      if (!(next >= 0xdc00 && next <= 0xdfff))
        throw new Error("INVALID_UNICODE");
    } else if (code >= 0xdc00 && code <= 0xdfff)
      throw new Error("INVALID_UNICODE");
  }
  return JSON.stringify(value);
}
const compareUtf8 = (a: string, b: string) => {
  const x = encoder.encode(a),
    y = encoder.encode(b);
  for (let i = 0; i < Math.min(x.length, y.length); i++)
    if (x[i] !== y[i]) return x[i]! - y[i]!;
  return x.length - y.length;
};
export function canonicalSnapshot(value: unknown): string {
  function emit(v: unknown, depth: number): string {
    if (depth > 128) throw new Error("SNAPSHOT_DEPTH_LIMIT");
    if (typeof v === "string") return scalarString(v);
    if (v === null || typeof v === "boolean") return JSON.stringify(v);
    if (typeof v === "number") {
      if (!Number.isSafeInteger(v)) throw new Error("UNSAFE_SNAPSHOT_NUMBER");
      return String(Object.is(v, -0) ? 0 : v);
    }
    if (Array.isArray(v))
      return "[" + v.map((x) => emit(x, depth + 1)).join(",") + "]";
    if (
      typeof v === "object" &&
      v !== null &&
      (Object.getPrototypeOf(v) === Object.prototype ||
        Object.getPrototypeOf(v) === null)
    ) {
      const obj = v as Record<string, unknown>;
      return (
        "{" +
        Object.keys(obj)
          .sort(compareUtf8)
          .map((key) => {
            if (["__proto__", "prototype", "constructor"].includes(key))
              throw new Error("RESERVED_JSON_KEY");
            return scalarString(key) + ":" + emit(obj[key], depth + 1);
          })
          .join(",") +
        "}"
      );
    }
    throw new Error("INVALID_SNAPSHOT_VALUE");
  }
  const result = emit(value, 0);
  if (encoder.encode(result).length > 2_097_152)
    throw new Error("SNAPSHOT_INPUT_LIMIT");
  return result;
}
/** Detect duplicate decoded keys before JSON.parse can discard evidence. */
export function parseSnapshotJson(input: string): unknown {
  if (encoder.encode(input).length > 2_097_152)
    throw new Error("SNAPSHOT_INPUT_LIMIT");
  let index = 0;
  const ws = () => {
    while (/[ \t\r\n]/.test(input[index] ?? "x")) index++;
  };
  const string = (): string => {
    const start = index++;
    let escaped = false;
    for (; index < input.length; index++) {
      const c = input[index];
      if (!escaped && c === '"') {
        index++;
        return JSON.parse(input.slice(start, index)) as string;
      }
      if (!escaped && c === "\\") escaped = true;
      else escaped = false;
    }
    throw new Error("INVALID_JSON_STRING");
  };
  function value(depth: number): void {
    if (depth > 128) throw new Error("SNAPSHOT_DEPTH_LIMIT");
    ws();
    const c = input[index];
    if (c === "{") {
      index++;
      ws();
      const keys = new Set<string>();
      if (input[index] === "}") {
        index++;
        return;
      }
      while (true) {
        ws();
        if (input[index] !== '"') throw new Error("INVALID_JSON_KEY");
        const key = string();
        if (keys.has(key)) throw new Error("DUPLICATE_JSON_KEY");
        keys.add(key);
        ws();
        if (input[index++] !== ":") throw new Error("INVALID_JSON_OBJECT");
        value(depth + 1);
        ws();
        const next = input[index++];
        if (next === "}") return;
        if (next !== ",") throw new Error("INVALID_JSON_OBJECT");
      }
    }
    if (c === "[") {
      index++;
      ws();
      if (input[index] === "]") {
        index++;
        return;
      }
      while (true) {
        value(depth + 1);
        ws();
        const next = input[index++];
        if (next === "]") return;
        if (next !== ",") throw new Error("INVALID_JSON_ARRAY");
      }
    }
    if (c === '"') {
      string();
      return;
    }
    const token =
      /^(?:true|false|null|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?)/.exec(
        input.slice(index),
      );
    if (!token) throw new Error("INVALID_JSON_VALUE");
    index += token[0].length;
  }
  value(0);
  ws();
  if (index !== input.length) throw new Error("TRAILING_JSON");
  const result: unknown = JSON.parse(input);
  if (result === null || typeof result !== "object" || Array.isArray(result))
    throw new Error("SNAPSHOT_OBJECT_REQUIRED");
  canonicalSnapshot(result);
  return result;
}
