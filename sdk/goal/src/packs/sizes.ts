// The sizes pack (raea cloud's one-size-first method of #112, now a rule): one size first. Every concept, variant and version
// is made in one size until a person approves the work in it; then each other size is recut from the approved version
// (11-28, Shane: "always does all concepts first in one size or aspect ratio ... and then once approved we can then do
// any other resizes ... generally lean toward 9:16 first"). The approval is the brief's `open` item about "sizes",
// answered by the person (`by`).
import { check, found } from "raea/check"
import type { Job } from "../facts.ts"
import { bookkeeping, sizeOf } from "./naming.ts"

export default check<Job>({ id: "sizes", text: "one size first: no other size before the first is approved", over: "job", at: ["render", "publish", "done"] }, async (j) => {
  const made = j.files.filter((f) => f.made && !bookkeeping(f.path) && (f.kind === "video" || f.kind === "image"))
  const sizes = new Map<string, string[]>()
  for (const f of made) {
    const s = sizeOf(f.path) ?? (f.width && f.height ? `${f.width}x${f.height}` : null)
    if (s) sizes.set(s, [...(sizes.get(s) ?? []), f.path])
  }
  if (sizes.size < 2) return
  const open = j.contract?.kind === "cut" ? (j.contract.cut?.open ?? []) : []
  const approved = open.find((o) => o.about === "sizes" && o.answer?.trim() && o.by?.trim())
  if (approved) return
  const [first, ...rest] = [...sizes.entries()].sort((a, b) => b[1].length - a[1].length)
  found({
    says: `made in ${sizes.size} sizes before a person approved the first: ${first[0]} (${first[1].length} files), then ${rest.map(([s, fs]) => `${s} (${fs.length})`).join(", ")}`,
    fix: `finish and show every ad in ${first[0]} first; recut the other sizes from the approved version once a person answers the brief's open item about "sizes" (with \`by\`)`,
  })
})
