// Кадр загрузки сборки Link (Phase 45-12/15): u32 BE длина дескриптора, дескриптор,
// u32 BE длина подписи, подпись, остаток — установщик. Зеркало Rust-разбора
// services/link_build_frame; расхождение ловит гейт check-link-frame (golden-вектор).

function u32be(n: number): Uint8Array {
  const out = new Uint8Array(4);
  new DataView(out.buffer).setUint32(0, n, false);
  return out;
}

export function buildUploadFrame(
  descriptor: Uint8Array,
  signature: Uint8Array,
  installer: Uint8Array,
): Uint8Array {
  const parts = [
    u32be(descriptor.length),
    descriptor,
    u32be(signature.length),
    signature,
    installer,
  ];
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let off = 0;
  for (const p of parts) {
    out.set(p, off);
    off += p.length;
  }
  return out;
}
