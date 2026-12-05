//! Hand-built ELF headers for the tests. The offsets here are written out from `docs/sources.md` E2 (derived from the
//! field order and natural alignment), not taken from the crate under test.

/// The fields of an ELF header, with the class and byte order as raw bytes so invalid ones can be built.
#[derive(Clone)]
pub struct Spec {
    pub class: u8,
    pub data: u8,
    pub ident_version: u8,
    pub osabi: u8,
    pub abi_version: u8,
    pub pad: [u8; 7],
    pub etype: u16,
    pub machine: u16,
    pub eversion: u32,
    pub entry: u64,
    pub phoff: u64,
    pub shoff: u64,
    pub flags: u32,
    pub ehsize: u16,
    pub phentsize: u16,
    pub phnum: u16,
    pub shentsize: u16,
    pub shnum: u16,
    pub shstrndx: u16,
}

impl Spec {
    /// A 64-bit little-endian header with distinct, recognisable values and no tables.
    pub fn elf64() -> Self {
        Self {
            class: 2,
            data: 1,
            ident_version: 1,
            osabi: 0,
            abi_version: 0,
            pad: [0; 7],
            etype: 3,
            machine: 62,
            eversion: 1,
            entry: 0x1122_3344_5566_7788,
            phoff: 0,
            shoff: 0,
            flags: 0xA1B2_C3D4,
            ehsize: 64,
            phentsize: 56,
            phnum: 0,
            shentsize: 64,
            shnum: 0,
            shstrndx: 0,
        }
    }

    /// A 32-bit little-endian header with distinct, recognisable values and no tables.
    pub fn elf32() -> Self {
        Self {
            class: 1,
            ehsize: 52,
            phentsize: 32,
            shentsize: 40,
            entry: 0x1122_3344,
            machine: 3,
            ..Self::elf64()
        }
    }

    pub fn msb(mut self) -> Self {
        self.data = 2;
        self
    }

    pub fn is32(&self) -> bool {
        self.class == 1
    }

    /// Size of the header of this spec's class: 52 or 64 (E2).
    pub fn header_len(&self) -> usize {
        if self.is32() { 52 } else { 64 }
    }

    fn put(&self, v: &mut [u8], off: usize, val: u64, n: usize) {
        let le = val.to_le_bytes();
        for i in 0..n {
            let b = le[i];
            if self.data == 2 {
                v[off + n - 1 - i] = b;
            } else {
                v[off + i] = b;
            }
        }
    }

    /// The header bytes only.
    pub fn bytes(&self) -> Vec<u8> {
        let mut v = vec![0u8; self.header_len()];
        v[0..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
        v[4] = self.class;
        v[5] = self.data;
        v[6] = self.ident_version;
        v[7] = self.osabi;
        v[8] = self.abi_version;
        v[9..16].copy_from_slice(&self.pad);
        self.put(&mut v, 16, u64::from(self.etype), 2);
        self.put(&mut v, 18, u64::from(self.machine), 2);
        self.put(&mut v, 20, u64::from(self.eversion), 4);
        if self.is32() {
            self.put(&mut v, 24, self.entry, 4);
            self.put(&mut v, 28, self.phoff, 4);
            self.put(&mut v, 32, self.shoff, 4);
            self.put(&mut v, 36, u64::from(self.flags), 4);
            self.put(&mut v, 40, u64::from(self.ehsize), 2);
            self.put(&mut v, 42, u64::from(self.phentsize), 2);
            self.put(&mut v, 44, u64::from(self.phnum), 2);
            self.put(&mut v, 46, u64::from(self.shentsize), 2);
            self.put(&mut v, 48, u64::from(self.shnum), 2);
            self.put(&mut v, 50, u64::from(self.shstrndx), 2);
        } else {
            self.put(&mut v, 24, self.entry, 8);
            self.put(&mut v, 32, self.phoff, 8);
            self.put(&mut v, 40, self.shoff, 8);
            self.put(&mut v, 48, u64::from(self.flags), 4);
            self.put(&mut v, 52, u64::from(self.ehsize), 2);
            self.put(&mut v, 54, u64::from(self.phentsize), 2);
            self.put(&mut v, 56, u64::from(self.phnum), 2);
            self.put(&mut v, 58, u64::from(self.shentsize), 2);
            self.put(&mut v, 60, u64::from(self.shnum), 2);
            self.put(&mut v, 62, u64::from(self.shstrndx), 2);
        }
        v
    }

    /// The header followed by zeros up to `total` bytes (a buffer big enough for the tables a test points at).
    pub fn image(&self, total: usize) -> Vec<u8> {
        let mut v = self.bytes();
        if v.len() < total {
            v.resize(total, 0);
        }
        v
    }

    /// Writes section header 0's `sh_size` and `sh_link` at `shoff` (E12; offsets of the Shdr in E2), growing `v`.
    pub fn put_shdr0(&self, v: &mut Vec<u8>, size: u64, link: u32) {
        let need = if self.is32() { 40 } else { 64 };
        let off = usize::try_from(self.shoff).unwrap();
        if v.len() < off + need {
            v.resize(off + need, 0);
        }
        if self.is32() {
            self.put(v, off + 20, size, 4);
            self.put(v, off + 24, u64::from(link), 4);
        } else {
            self.put(v, off + 32, size, 8);
            self.put(v, off + 40, u64::from(link), 4);
        }
    }
}
