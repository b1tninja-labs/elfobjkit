//! The GNU symbol hash table (`.gnu.hash`, `DT_GNU_HASH`), from the Linux extensions to the gABI (cited as `gnu-gabi`,
//! "Hashes" and "Section Headers").
//!
//! Layout (`gnu-gabi`): four 4-byte words (`nbuckets`, `symoffset`, `bitmask-words`, `bloom-shift`), then
//! `bitmask-words` bloom filter words as wide as an address of the class, then `nbuckets` 4-byte buckets, then the chain
//! of 4-byte hash values. All are in the file's byte order. A bucket holds the `.dynsym` index of its first symbol, or 0;
//! the chain word of symbol `i` is the word `i - symoffset` after the buckets; its low bit marks the last symbol of a
//! bucket and the other 31 bits are those of the symbol's hash.
//!
//! `gnu-gabi` gives no size for the table. A section has `sh_size`; for `DT_GNU_HASH` the table is bounded by the end of
//! the file-backed part of the `PT_LOAD` segment that holds it. No read passes those bytes.
//!
//! `gnu-gabi` does not say what a table with no bloom words, or a number of them that is not a power of two, means. This
//! reader skips the filter when there are none (the filter only shortens a miss) and otherwise applies the formula as
//! written; both are reported by [`GnuHash::violations`].

use crate::dynamic::Dynamic;
use crate::elf::Elf;
use crate::error::{Error, Violation};
use crate::ident::{Class, Data};
use crate::phdr::PT_LOAD;
use crate::rd::Rd;
use crate::shdr::SectionHeader;

/// `DT_GNU_HASH` (`gnu-gabi`): the address of the GNU hash table.
pub const DT_GNU_HASH: i64 = 0x6fff_fef5;
/// `SHT_GNU_HASH` (`gnu-gabi`): a section holding the GNU hash table.
pub const SHT_GNU_HASH: u32 = 0x6fff_fff6;

/// Bytes of the four metadata words.
const HEADER: u64 = 16;
const WHAT: &str = "GNU hash table";

/// The GNU hash of `name` (`gnu-gabi`): start at 5381, then `h * 33 + c` for each unsigned byte, kept to 32 bits. The
/// bytes are read up to the first NUL. The document hashes the name without any `@version` suffix; `.dynsym` names are
/// passed as they are, so a caller holding a suffixed name removes the suffix first.
#[must_use]
pub fn gnu_hash(name: &[u8]) -> u32 {
    name.iter()
        .take_while(|&&c| c != 0)
        .fold(5381_u32, |h, &c| {
            h.wrapping_mul(33).wrapping_add(u32::from(c))
        })
}

/// A GNU hash table (`gnu-gabi`) over borrowed bytes. The header is read once; every other word is read when asked,
/// inside those bytes.
#[derive(Debug, Clone, Copy)]
pub struct GnuHash<'a> {
    bytes: &'a [u8],
    class: Class,
    data: Data,
    nbuckets: u32,
    symoffset: u32,
    bloom_words: u32,
    bloom_shift: u32,
}

impl<'a> GnuHash<'a> {
    /// Reads the header and checks that the bloom words and the buckets lie inside `bytes`. The chain is whatever
    /// follows them.
    ///
    /// # Errors
    ///
    /// [`Error::Truncated`] when `bytes` is under 16 bytes or too short for the bloom words and buckets the header
    /// claims.
    pub fn parse(bytes: &'a [u8], class: Class, data: Data) -> Result<Self, Error> {
        let r = Rd { b: bytes, data };
        let t = Self {
            bytes,
            class,
            data,
            nbuckets: r.u32(0)?,
            symoffset: r.u32(4)?,
            bloom_words: r.u32(8)?,
            bloom_shift: r.u32(12)?,
        };
        let need = t.chain_start();
        if need > bytes.len() as u64 {
            return Err(Error::Truncated {
                need,
                have: bytes.len() as u64,
            });
        }
        Ok(t)
    }

    /// `nbuckets`.
    #[must_use]
    pub const fn nbuckets(&self) -> u32 {
        self.nbuckets
    }

    /// `symoffset`: the `.dynsym` index of the first symbol the table covers.
    #[must_use]
    pub const fn symoffset(&self) -> u32 {
        self.symoffset
    }

    /// `bitmask-words`: the number of bloom filter words.
    #[must_use]
    pub const fn bloom_words(&self) -> u32 {
        self.bloom_words
    }

    /// `bloom-shift`.
    #[must_use]
    pub const fn bloom_shift(&self) -> u32 {
        self.bloom_shift
    }

    /// `C` of the document: the bits in one bloom word, 32 or 64.
    const fn word_bits(&self) -> u32 {
        match self.class {
            Class::Elf32 => 32,
            Class::Elf64 => 64,
        }
    }

    const fn buckets_start(&self) -> u64 {
        // At most 16 + (2^32 - 1) * 8, far inside u64.
        HEADER + self.bloom_words as u64 * (self.word_bits() / 8) as u64
    }

    const fn chain_start(&self) -> u64 {
        self.buckets_start() + self.nbuckets as u64 * 4
    }

    /// The number of whole chain words in the bytes. It is not a symbol count: for a table found through `DT_GNU_HASH`
    /// the bytes run to the end of the segment, and a section whose buckets are all empty may hold no chain at all
    /// while symbols follow `symoffset` (seen in real files).
    #[must_use]
    pub const fn chain_len(&self) -> u64 {
        // `parse` checked that `chain_start` is inside the bytes.
        (self.bytes.len() as u64 - self.chain_start()) / 4
    }

    fn u32_at(&self, off: u64) -> Option<u32> {
        Rd {
            b: self.bytes,
            data: self.data,
        }
        .u32(usize::try_from(off).ok()?)
        .ok()
    }

    /// Bloom word `i`, zero-extended in ELF32; `None` at or past `bitmask-words`.
    #[must_use]
    pub fn bloom_word(&self, i: u32) -> Option<u64> {
        if i >= self.bloom_words {
            return None;
        }
        let off = HEADER + u64::from(i) * u64::from(self.word_bits() / 8);
        match self.class {
            Class::Elf32 => self.u32_at(off).map(u64::from),
            Class::Elf64 => Rd {
                b: self.bytes,
                data: self.data,
            }
            .u64(usize::try_from(off).ok()?)
            .ok(),
        }
    }

    /// `bucket[i]`, or `None` at or past `nbuckets`.
    #[must_use]
    pub fn bucket(&self, i: u32) -> Option<u32> {
        if i >= self.nbuckets {
            return None;
        }
        self.u32_at(self.buckets_start() + u64::from(i) * 4)
    }

    /// The chain word of `.dynsym` index `symbol`; `None` below `symoffset` or past the bytes.
    #[must_use]
    pub fn chain_value(&self, symbol: u32) -> Option<u32> {
        let i = u64::from(symbol.checked_sub(self.symoffset)?);
        // `i` is under 2^32 and `chain_start` under 2^36; a word past the bytes is `None`.
        self.u32_at(self.chain_start() + i * 4)
    }

    /// The bloom filter's answer for a name's hash: `false` means the name is not in the table. `true` when there is no
    /// filter word. A shift of 32 or more leaves no hash bits, so the second bit is bit 0.
    #[must_use]
    pub fn may_contain(&self, hash: u32) -> bool {
        let c = self.word_bits();
        let Some(last) = self.bloom_words.checked_sub(1) else {
            return true;
        };
        let Some(word) = self.bloom_word((hash / c) & last) else {
            return true;
        };
        let second = hash.checked_shr(self.bloom_shift).unwrap_or(0);
        let mask = (1_u64 << (hash & (c - 1))) | (1_u64 << (second & (c - 1)));
        word & mask == mask
    }

    /// Looks `name` up: the bloom filter, then the chain from `bucket[gnu_hash(name) % nbuckets]`. `is_match` is asked,
    /// for each symbol whose chain word agrees with the hash in its upper 31 bits, whether that symbol has the wanted
    /// name; the first it accepts is returned. The walk ends at a set low bit or at the end of the bytes. An empty
    /// bucket, a bucket below `symoffset` and `nbuckets` 0 give `None`.
    pub fn lookup(&self, name: &[u8], mut is_match: impl FnMut(u32) -> bool) -> Option<u32> {
        let hash = gnu_hash(name);
        let slot = hash.checked_rem(self.nbuckets)?;
        if !self.may_contain(hash) {
            return None;
        }
        let first = self.bucket(slot)?;
        if first == 0 {
            return None;
        }
        // The index rises each step and `chain_value` is `None` past the bytes, so the walk ends.
        for symbol in first..=u32::MAX {
            let value = self.chain_value(symbol)?;
            if value | 1 == hash | 1 && is_match(symbol) {
                return Some(symbol);
            }
            if value & 1 != 0 {
                return None;
            }
        }
        None
    }

    /// The largest bucket value.
    fn last_first(&self) -> u32 {
        (0..self.nbuckets)
            .map_while(|i| self.bucket(i))
            .max()
            .unwrap_or(0)
    }

    /// What is wrong with the table, at most one of each kind: no buckets, a number of bloom words that is zero or not
    /// a power of two, a non-zero bucket below `symoffset`, and a chain that runs past the bytes without its end mark
    /// (only the chain of the highest bucket is walked: every earlier one ends where it does or sooner). One pass over
    /// the buckets and one chain.
    #[must_use]
    pub fn violations(&self) -> Vec<Violation> {
        let mut v = Vec::new();
        if self.nbuckets == 0 {
            v.push(Violation::GnuHashNoBuckets);
        }
        if !self.bloom_words.is_power_of_two() {
            v.push(Violation::GnuHashBloomWords {
                words: self.bloom_words,
            });
        }
        let low = (0..self.nbuckets)
            .map_while(|i| self.bucket(i).map(|b| (i, b)))
            .find(|&(_, b)| b != 0 && b < self.symoffset);
        if let Some((bucket, index)) = low {
            v.push(Violation::GnuHashBucketBelowSymoffset { bucket, index });
        }
        let index = self.last_first();
        if index != 0 && index >= self.symoffset {
            let ends = (index..=u32::MAX)
                .map_while(|s| self.chain_value(s))
                .any(|c| c & 1 != 0);
            if !ends {
                v.push(Violation::GnuHashChainUnterminated { index });
            }
        }
        v
    }
}

impl<'a> Elf<'a> {
    /// The GNU hash table in a `SHT_GNU_HASH` section; `Ok(None)` for other sections.
    ///
    /// # Errors
    ///
    /// The section bytes' [`Error::OutOfBounds`] and the errors of [`GnuHash::parse`].
    pub fn gnu_hash(&self, sh: &SectionHeader) -> Result<Option<GnuHash<'a>>, Error> {
        if sh.sh_type != SHT_GNU_HASH {
            return Ok(None);
        }
        let bytes = self.section_bytes(sh)?;
        let ident = &self.header.ident;
        GnuHash::parse(bytes, ident.class, ident.data).map(Some)
    }

    /// The GNU hash table at the address `DT_GNU_HASH` gives; `Ok(None)` when the dynamic table has no such tag. The
    /// bytes are those from that address to the end of the file-backed part of the first `PT_LOAD` segment holding it
    /// (or to the end of the buffer, if the file is shorter), since the table's size is not recorded.
    ///
    /// # Errors
    ///
    /// [`Error::NotMapped`] when no load segment holds the address, the errors of [`Elf::map_vaddr`] and of
    /// [`GnuHash::parse`].
    pub fn gnu_hash_from_dynamic(
        &self,
        dynamic: &Dynamic<'a>,
    ) -> Result<Option<GnuHash<'a>>, Error> {
        let Some(addr) = dynamic.value_of(DT_GNU_HASH) else {
            return Ok(None);
        };
        let not_mapped = || Error::NotMapped {
            what: WHAT,
            addr,
            len: HEADER,
        };
        let len = self
            .program_headers()?
            .iter()
            .filter(|p| p.p_type == PT_LOAD)
            .find_map(|p| {
                let delta = addr.checked_sub(p.vaddr)?;
                let rest = p.filesz.checked_sub(delta).filter(|&r| r != 0)?;
                let off = p.offset.checked_add(delta)?;
                Some(rest.min((self.bytes.len() as u64).saturating_sub(off)))
            })
            .ok_or_else(not_mapped)?;
        let bytes = self.map_vaddr(WHAT, addr, len)?;
        let ident = &self.header.ident;
        GnuHash::parse(bytes, ident.class, ident.data).map(Some)
    }
}
