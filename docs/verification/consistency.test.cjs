const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const root = path.resolve(__dirname, "../..");
const read = (file) => fs.readFileSync(path.join(root, file), "utf8");
const index = read("docs/execution/README.md");
const tasks = new Map(
  index
    .split("\n")
    .filter((line) => /^\| T-\d{3} \|/.test(line))
    .map((line) => {
      const cells = line.split("|").map((s) => s.trim());
      return [
        cells[1],
        {
          dependencies: [...cells[3].matchAll(/T-\d{3}/g)]
            .map((m) => m[0])
            .sort(),
          status: cells[4],
        },
      ];
    }),
);
test("task index, brief statuses and acceptance dependency graph agree", () => {
  const allowed = [
    "NOT_STARTED",
    "IN_PROGRESS",
    "CHECKS_PASSED",
    "ACCEPTANCE_COMPLETE",
    "HELD_ON_NAMED_GATE",
  ];
  const files = fs
    .readdirSync(path.join(root, "docs/execution/tasks"))
    .filter((f) => /^T-\d{3}\.md$/.test(f));
  assert.deepEqual(
    files.map((f) => f.slice(0, -3)).sort(),
    [...tasks.keys()].sort(),
  );
  for (const [id, task] of tasks) {
    assert(allowed.includes(task.status), `${id}: invalid index status`);
    const brief = read(`docs/execution/tasks/${id}.md`);
    const status = /^\*\*Status:\*\* ([A-Z_]+)$/m.exec(brief)?.[1];
    assert.equal(status, task.status, `${id}: status drift`);
    const line = brief.split("\n").find((l) => l.includes("Dependencies:"));
    assert(line, `${id}: dependencies absent`);
    const actual = [
      ...line.slice(line.indexOf("Dependencies:")).matchAll(/T-\d{3}/g),
    ]
      .map((m) => m[0])
      .sort();
    assert.deepEqual(actual, task.dependencies, `${id}: dependency drift`);
    for (const dep of actual)
      assert(tasks.has(dep) && dep !== id, `${id}: invalid dependency ${dep}`);
  }
  function visit(id, stack = new Set(), done = new Set()) {
    assert(!stack.has(id), `Dependency cycle at ${id}`);
    if (done.has(id)) return;
    const next = new Set(stack).add(id);
    for (const dep of tasks.get(id).dependencies) visit(dep, next, done);
    done.add(id);
  }
  for (const id of tasks.keys()) visit(id);
});
test("selected decisions, operational proposals and unverified gates stay distinct", () => {
  const register = JSON.parse(read("docs/specification/core-decisions.json"));
  assert.equal(register.contractReleaseStatus, "DRAFT");
  assert.equal(
    new Set(register.records.map((r) => r.id)).size,
    register.records.length,
  );
  const status = {
    PRODUCT_CONFIRMED: "CONFIRMED",
    DESIGN_SELECTED: "SELECTED_DRAFT",
    OPERATIONAL_PROPOSAL: "PROPOSED",
    IMPLEMENTATION_GATE: "OPEN",
    EXTERNAL_EVIDENCE_GATE: "OPEN",
    OWNER_POLICY_GATE: "OPEN",
  };
  for (const item of register.records) {
    assert.equal(
      item.status,
      status[item.classification],
      `${item.id}: evidence/decision classification drift`,
    );
    assert(
      fs.existsSync(path.join(root, item.canonical)),
      `${item.id}: missing canonical owner`,
    );
    assert(
      item.tasks.length > 0,
      `${item.id}: no implementation/acceptance owner`,
    );
    for (const id of item.tasks)
      assert(tasks.has(id), `${item.id}: missing task ${id}`);
  }
});
test("PR tasks form a valid graph inside the work-package graph and cover every requirement", () => {
  const dir = "docs/execution/slices";
  const slices = new Map();
  for (const file of fs.readdirSync(path.join(root, dir)).sort()) {
    if (!/^T-\d{3}\.md$/.test(file)) continue;
    const parent = file.slice(0, -3);
    assert(tasks.has(parent), `${file}: no such work package`);
    for (const part of read(`${dir}/${file}`).split(/^### /m).slice(1)) {
      const id = /^(T-\d{3}-\d{2}) — \S/.exec(part)?.[1];
      assert(id, `${file}: malformed PR-task heading`);
      assert(id.startsWith(parent), `${id}: filed under ${parent}`);
      assert(!slices.has(id), `${id}: duplicate`);
      const depends = /^- \*\*Depends on:\*\* (.+)$/m.exec(part)?.[1];
      const meta =
        /^- \*\*Kind:\*\* (code|decision record|evidence run) · \*\*Area:\*\* .+ · \*\*Size:\*\* [SML] · \*\*Requirements:\*\* (.+)$/m.exec(
          part,
        );
      assert(depends && meta, `${id}: metadata lines absent or malformed`);
      const dependencies = [...depends.matchAll(/T-\d{3}-\d{2}/g)].map(
        (m) => m[0],
      );
      assert(
        dependencies.length > 0 || depends.trim() === "None",
        `${id}: dependencies must be PR-task identifiers or None`,
      );
      const required = ["Goal", "Change", "Files", "Done when", "Do not"];
      if (meta[1] === "code") required.push("Tests");
      for (const section of required)
        assert(part.includes(`**${section}.**`), `${id}: no ${section}`);
      slices.set(id, {
        dependencies,
        text: part
          .split("**Do not.**")[0]
          .replace(/^- \*\*Depends on:.*$/m, ""),
        requirements: [...meta[2].matchAll(/REQ-(?:[A-Z0-9]+-)+\d{2}/g)].map(
          (m) => m[0],
        ),
      });
    }
  }
  const upstream = (id, seen = new Set()) => {
    for (const dep of tasks.get(id).dependencies)
      if (!seen.has(dep)) upstream(dep, seen.add(dep));
    return seen;
  };
  const packages = new Set([...slices.keys()].map((id) => id.slice(0, 5)));
  for (const id of tasks.keys())
    assert(id === "T-001" || packages.has(id), `${id}: no PR tasks`);
  for (const [id, slice] of slices) {
    const parent = id.slice(0, 5);
    for (const dep of slice.dependencies) {
      assert(slices.has(dep) && dep !== id, `${id}: invalid dependency ${dep}`);
      const other = dep.slice(0, 5);
      assert(
        other === parent || upstream(parent).has(other),
        `${id}: ${dep} is outside the dependencies of ${parent} in the index`,
      );
    }
  }
  const done = new Set();
  const visit = (id, stack = new Set()) => {
    assert(!stack.has(id), `PR-task dependency cycle at ${id}`);
    if (done.has(id)) return;
    const next = new Set(stack).add(id);
    for (const dep of slices.get(id).dependencies) visit(dep, next);
    done.add(id);
  };
  for (const id of slices.keys()) visit(id);
  const before = (id, seen = new Set()) => {
    for (const dep of slices.get(id).dependencies)
      if (!seen.has(dep)) before(dep, seen.add(dep));
    return seen;
  };
  for (const [id, slice] of slices) {
    const earlier = before(id);
    for (const [ref] of slice.text.matchAll(/T-\d{3}-\d{2}/g))
      assert(
        ref === id ||
          earlier.has(ref) ||
          (slices.has(ref) && before(ref).has(id)),
        `${id}: uses ${ref} without depending on it`,
      );
  }
  const covered = new Set(
    [...slices.values()].flatMap((slice) => slice.requirements),
  );
  const rows = read("docs/REQUIREMENTS_TRACEABILITY.md")
    .split("\n")
    .filter((row) => row.startsWith("| REQ-"))
    .map((row) => row.split("|").map((cell) => cell.trim()));
  const known = new Set(rows.map((cells) => cells[1]));
  for (const requirement of covered)
    assert(known.has(requirement), `Unknown requirement ${requirement}`);
  for (const cells of rows) {
    if (cells[3] === "NONE") continue;
    assert(covered.has(cells[1]), `${cells[1]}: no PR task delivers it`);
    for (const [task] of cells[3].matchAll(/T-\d{3}/g))
      assert(
        task === "T-001" ||
          [...slices].some(
            ([id, slice]) =>
              id.startsWith(task) && slice.requirements.includes(cells[1]),
          ),
        `${cells[1]}: ${task} has no PR task tagged with it`,
      );
  }
  const plan = read("docs/execution/MILESTONES.md");
  for (const id of slices.keys())
    assert(plan.includes(`[${id}](`), `${id}: absent from the milestone plan`);
});
