//! Writing a `RefVec` or a `RefBox` asks nothing of the decoder of `T` (SW-94): a type that can only be written goes
//! into both. A list that was read carries its decoder and is written back as an encode of its decoded elements would
//! be, also where the elements align differently or stand among other lengths. A box that was read is copied: its
//! bytes are the same wherever it goes.

use shrink_wrap::prelude::*;
use shrink_wrap::tail_bytes::TailBytes;
use shrink_wrap::{BufReader, BufWriter, BufWriterOwned, ElementSize, Error};

/// Can be written and not read: with a bound on `DeserializeShrinkWrap` in the writers this file does not compile.
struct WriteOnly(u16);

impl SerializeShrinkWrap for WriteOnly {
    const ELEMENT_SIZE: ElementSize = ElementSize::Sized { size_bits: 16 };

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
        wr.write_u16(self.0)
    }
}

impl SerializeShrinkWrapOwned for WriteOnly {
    const ELEMENT_SIZE: ElementSize = ElementSize::Sized { size_bits: 16 };

    fn ser_shrink_wrap_owned(&self, wr: &mut BufWriterOwned) -> Result<(), Error> {
        wr.write_u16(self.0)
    }
}

#[test]
fn a_type_that_is_only_written_is_served() {
    let items = [WriteOnly(1), WriteOnly(2)];
    let list = RefVec::Slice { slice: &items };
    let plain = RefVec::Slice {
        slice: &[1u16, 2][..],
    };
    let (mut a, mut b) = ([0u8; 16], [0u8; 16]);
    let expected = plain.to_ww_bytes(&mut a).unwrap();
    assert_eq!(list.to_ww_bytes(&mut b).unwrap(), expected);
    assert_eq!(list.to_ww_bytes_owned().unwrap(), expected);

    let boxed = RefBox::new(&items[0]);
    let expected = WriteOnly(1).to_ww_bytes(&mut a).unwrap();
    assert_eq!(boxed.to_ww_bytes(&mut b).unwrap(), expected);
    assert_eq!(boxed.to_ww_bytes_owned().unwrap(), expected);
}

/// Bits, then a byte: where it starts decides how much padding it has.
#[derive_shrink_wrap(borrowed, owned, sized, derive(Debug, Clone, Copy, PartialEq))]
struct Padded {
    flag: bool,
    byte: u8,
}

/// An evolvable element with lengths and a box of its own.
#[derive_shrink_wrap(owned(feature = "std"), derive(Debug, Clone, PartialEq))]
struct Node<'i> {
    flag: bool,
    name: &'i str,
    marks: RefVec<'i, U3>,
    next: Option<RefBox<'i, Node<'i>>>,
}

/// Its lengths are among those of whatever it is in.
#[derive_shrink_wrap(
    owned(feature = "std"),
    final_structure,
    derive(Debug, Clone, PartialEq)
)]
struct Flat<'i> {
    flag: bool,
    names: RefVec<'i, &'i str>,
}

/// `lead_bits` bits, a length, the value, another length: it starts off a byte boundary and among other lengths.
fn write_at<T: SerializeShrinkWrap>(lead_bits: usize, value: &T) -> Vec<u8> {
    let mut buf = [0u8; 256];
    let mut wr = BufWriter::new(&mut buf);
    for _ in 0..lead_bits {
        wr.write_bool(true).unwrap();
    }
    wr.write_rev_len(lead_bits).unwrap();
    wr.write(value).unwrap();
    wr.write_rev_len(9).unwrap();
    wr.finish_and_take().unwrap().to_vec()
}

fn write_owned_at<T: SerializeShrinkWrapOwned>(lead_bits: usize, value: &T) -> Vec<u8> {
    let mut wr = BufWriterOwned::new();
    for _ in 0..lead_bits {
        wr.write_bool(true).unwrap();
    }
    wr.write_rev_len(lead_bits).unwrap();
    wr.write(value).unwrap();
    wr.write_rev_len(9).unwrap();
    wr.finish_and_take().unwrap()
}

fn read_at<'i, T: DeserializeShrinkWrap<'i>>(lead_bits: usize, bytes: &'i [u8]) -> T {
    let mut rd = BufReader::new(bytes);
    for _ in 0..lead_bits {
        rd.read_bool().unwrap();
    }
    assert_eq!(rd.read_rev_len(), Ok(lead_bits));
    let value = rd.read().unwrap();
    assert_eq!(rd.read_rev_len(), Ok(9));
    value
}

/// Written at one bit, read, and written at every other: the bytes are those of `value` written there.
macro_rules! check_every_move {
    ($value:expr, $ty:ty $(, $owned:ident)?) => {
        let value = $value;
        for from in 0..=9 {
            let read_from = write_at(from, &value);
            let read: $ty = read_at(from, &read_from);
            for to in 0..=9 {
                let expected = write_at(to, &value);
                assert_eq!(write_at(to, &read), expected, "from bit {from} to {to}");
                $(assert_eq!($owned(to, &read), expected, "owned, {from} to {to}");)?
            }
        }
    };
}

#[test]
fn a_read_list_is_written_anywhere() {
    let padded = [(true, 1), (false, 2), (true, 0xFF)].map(|(flag, byte)| Padded { flag, byte });
    check_every_move!(
        RefVec::Slice { slice: &padded },
        RefVec<'_, Padded>,
        write_owned_at
    );
    check_every_move!(
        RefVec::Slice { slice: &[1u8, 2] },
        RefVec<'_, u8>,
        write_owned_at
    );
    check_every_move!(
        RefVec::Slice { slice: &[1u32, 2] },
        RefVec<'_, u32>,
        write_owned_at
    );
    check_every_move!(
        RefVec::Slice {
            slice: &[true, false]
        },
        RefVec<'_, bool>
    );
    check_every_move!(RefVec::<u32>::new(), RefVec<'_, u32>, write_owned_at);
    check_every_move!(RefVec::<Padded>::new(), RefVec<'_, Padded>, write_owned_at);
}

#[test]
fn a_read_list_of_values_with_lengths_is_written_anywhere() {
    let marks = [1, 5, 7].map(|m| U3::new(m).unwrap());
    let last = Node {
        flag: true,
        name: "last",
        marks: RefVec::Slice { slice: &marks },
        next: None,
    };
    let first = Node {
        flag: false,
        name: "",
        marks: RefVec::new(),
        next: Some(RefBox::new(&last)),
    };
    let nodes = [first.clone(), last.clone()];
    check_every_move!(RefVec::Slice { slice: &nodes }, RefVec<'_, Node<'_>>);
    check_every_move!(RefBox::new(&first), RefBox<'_, Node<'_>>);

    let flats = [&["a", "bcd"][..], &[], &["ef"]].map(|names| Flat {
        flag: true,
        names: RefVec::Slice { slice: names },
    });
    check_every_move!(RefVec::Slice { slice: &flats }, RefVec<'_, Flat<'_>>);
}

#[test]
fn a_list_made_by_hand_is_written_and_a_malformed_one_is_an_error() {
    let list = RefVec::Buf(RefVecBuf::<Padded>::new(
        BufReader::new(&[0x80, 1, 0, 2]),
        2,
    ));
    let mut buf = [0u8; 16];
    let same = [(true, 1), (false, 2)].map(|(flag, byte)| Padded { flag, byte });
    let expected = RefVec::Slice { slice: &same }.to_ww_bytes(&mut buf);
    assert_eq!(list.to_ww_bytes(&mut [0u8; 16]), expected);

    let missing = RefVec::Buf(RefVecBuf::<Padded>::new(BufReader::new(&[]), 1000));
    assert!(missing.to_ww_bytes(&mut [0u8; 16]).is_err());
    assert!(missing.to_ww_bytes_owned().is_err());
}

/// A list or a box from a `static` goes where one of a shorter lifetime is asked for, elements included.
#[test]
fn covariant_in_the_lifetime() {
    fn list<'s>(v: RefVec<'static, &'static str>) -> RefVec<'s, &'s str> {
        v
    }
    fn boxed<'s>(v: RefBox<'static, &'static str>) -> RefBox<'s, &'s str> {
        v
    }
    fn list_buf<'s>(v: RefVecBuf<'static, &'static str>) -> RefVecBuf<'s, &'s str> {
        v
    }
    let read = list(RefVec::from_ww_bytes(&[b'a', 0x11]).unwrap());
    assert_eq!(read.iter().next(), Some(Ok("a")));
    assert_eq!(read.to_ww_bytes(&mut [0u8; 16]), Ok(&[b'a', 0x11][..]));
    assert_eq!(
        boxed(RefBox::from_ww_bytes(&[b'a', 0x01]).unwrap()).read(),
        Ok("a")
    );
    let rd = BufReader::new(b"a");
    assert_eq!(list_buf(RefVecBuf::new(rd, 1)).elements_count(), 1);
}

#[test]
fn copy_send_and_sync_as_the_elements_are() {
    fn copy<T: Copy + Send + Sync>() {}
    fn clone<T: Clone + Send + Sync>() {}
    copy::<RefVec<'static, u16>>();
    clone::<RefVec<'static, Node<'static>>>();
    clone::<RefBox<'static, Node<'static>>>();
    // a list that was read holds no element
    copy::<RefVecBuf<'static, Node<'static>>>();
}

/// The decoder is a pointer more, and nothing else is.
#[test]
fn a_read_list_grows_by_a_pointer() {
    let pointer = size_of::<usize>();
    assert_eq!(
        size_of::<RefVecBuf<'_, u16>>(),
        size_of::<BufReader>() + 2 * pointer
    );
    // a box needs no decoder to be written, so it is what it was
    assert_eq!(size_of::<RefBox<'_, u16>>(), size_of::<BufReader>());
    assert_eq!(
        size_of::<RefVec<'_, u16>>(),
        size_of::<RefVecBuf<'_, u16>>()
    );
}

/// Every kind of body: nothing, bits, a tail that takes what is left, lists, boxes, one of another size.
#[derive_shrink_wrap(borrowed, ww_repr = u4, derive(Debug, Clone))]
enum Body<'i> {
    Empty,
    Bits(bool, U3),
    Tail {
        n: u16,
        rest: TailBytes<'i>,
    },
    Lists {
        a: RefVec<'i, u16>,
        b: RefVec<'i, &'i str>,
    },
    Boxes(RefBox<'i, Body<'i>>, Option<RefBox<'i, Body<'i>>>),
    Bounded {
        size: TailSize<2>,
        name: &'i str,
    },
}

/// The box after a bool, after a nibble and among lengths, in the order a derived type writes it.
#[derive_shrink_wrap(borrowed)]
struct Among<'i, T> {
    flag: bool,
    first: RefBox<'i, T>,
    nibble: Nibble,
    second: Option<RefBox<'i, T>>,
    name: &'i str,
    last: RefBox<'i, T>,
}

/// The box last, in what a slot in front of it says is there.
#[derive_shrink_wrap(borrowed)]
struct LastInSlot<'i, T> {
    flag: bool,
    size: TailSize<2>,
    last: RefBox<'i, T>,
}

fn bytes_of<T: SerializeShrinkWrap>(value: &T) -> Vec<u8> {
    value.to_ww_bytes(&mut [0u8; 1024]).unwrap().to_vec()
}

/// A box of `value` that was read is written as one of `value` itself, wherever it goes.
macro_rules! check_box {
    ($value:expr, $ty:ty) => {
        let value = $value;
        check_every_move!(RefBox::new(&value), RefBox<'_, $ty>);

        let alone = bytes_of(&RefBox::new(&value));
        let read = RefBox::<$ty>::from_ww_bytes(&alone).unwrap();
        assert!(matches!(read, RefBox::Buf { .. }));
        assert_eq!(format!("{:?}", read.read().unwrap()), format!("{value:?}"));
        assert_eq!(bytes_of(&read), alone);
        let among = |b: &RefBox<'_, $ty>| {
            bytes_of(&Among {
                flag: true,
                first: b.clone(),
                nibble: Nibble::new(9).unwrap(),
                second: Some(b.clone()),
                name: "x",
                last: b.clone(),
            })
        };
        let in_slot = |b: &RefBox<'_, $ty>| {
            bytes_of(&LastInSlot {
                flag: true,
                size: TailSize(0),
                last: b.clone(),
            })
        };
        assert_eq!(among(&read), among(&RefBox::new(&value)));
        assert_eq!(in_slot(&read), in_slot(&RefBox::new(&value)));
    };
}

#[test]
fn a_read_box_has_the_bytes_of_its_value_everywhere() {
    check_box!(true, bool);
    check_box!(Nibble::new(5).unwrap(), Nibble);
    check_box!(U3::new(5).unwrap(), U3);
    check_box!(0x1234_5678u32, u32);
    check_box!(UNib32(300), UNib32);
    check_box!("text", &str);
    check_box!("", &str);
    check_box!((), ());
    check_box!((true, 7u8, "a"), (bool, u8, &str));
    check_box!(Some(3u8), Option<u8>);
    check_box!(None::<&str>, Option<&str>);
    check_box!([true, false, true], [bool; 3]);
    check_box!(RefVec::Slice { slice: &[1u8, 2] }, RefVec<'_, u8>);
    check_box!(RefVec::Slice { slice: &["a", ""] }, RefVec<'_, &str>);
    check_box!(RefVec::Slice { slice: &[true] }, RefVec<'_, bool>);
    check_box!(RefBox::new(&"boxed"), RefBox<'_, &str>);
    check_box!(
        Padded {
            flag: true,
            byte: 2
        },
        Padded
    );

    let bits = Body::Bits(true, U3::new(6).unwrap());
    let tail = Body::Tail {
        n: 7,
        rest: TailBytes(&[1, 2, 3]),
    };
    let boxes = Body::Boxes(RefBox::new(&tail), Some(RefBox::new(&bits)));
    let deeper = Body::Boxes(RefBox::new(&boxes), None);
    let lists = Body::Lists {
        a: RefVec::Slice { slice: &[1, 2, 3] },
        b: RefVec::Slice {
            slice: &["abc", "", "d"],
        },
    };
    for body in [
        Body::Empty,
        bits.clone(),
        tail.clone(),
        lists,
        boxes.clone(),
        deeper,
    ] {
        check_box!(body, Body<'_>);
    }
    // the slot is filled in by the write, so what is read has its size
    let bounded = Body::Bounded {
        size: TailSize(4),
        name: "abc",
    };
    check_box!(bounded, Body<'_>);
}

/// A value of a later version than [OldNote].
#[derive_shrink_wrap(borrowed, derive(Debug, Clone, PartialEq))]
struct NewNote<'i> {
    id: u16,
    #[default = None]
    text: Option<&'i str>,
}

#[derive_shrink_wrap(borrowed, derive(Debug, Clone, PartialEq))]
struct OldNote {
    id: u16,
}

#[test]
fn fields_of_a_newer_version_are_kept() {
    let new = NewNote {
        id: 7,
        text: Some("kept"),
    };
    let sent = bytes_of(&Among {
        flag: false,
        first: RefBox::new(&new),
        nibble: Nibble::new(1).unwrap(),
        second: None,
        name: "",
        last: RefBox::new(&new),
    });
    // read and written by a build that knows only `id`
    let old = Among::<OldNote>::from_ww_bytes(&sent).unwrap();
    assert_eq!(old.first.read(), Ok(OldNote { id: 7 }));
    let passed_on = bytes_of(&old);
    assert_eq!(passed_on, sent);
    let back = Among::<NewNote<'_>>::from_ww_bytes(&passed_on).unwrap();
    assert_eq!(
        (back.first.read(), back.last.read()),
        (Ok(new.clone()), Ok(new))
    );
    let still_old = Among::<OldNote>::from_ww_bytes(&passed_on).unwrap();
    assert_eq!(still_old.last.read(), Ok(OldNote { id: 7 }));
}

/// A body cut anywhere is passed on in its own size: what is around it reads as it was, and its reader gets the
/// error it would have got from the first sender.
#[test]
fn a_cut_value_stays_within_its_own_bytes() {
    let whole = bytes_of(&NewNote {
        id: 0x0102,
        text: Some("text"),
    });
    let mut failed = 0;
    for len in 0..=whole.len() {
        let cut = RefBox::<NewNote<'_>>::Buf {
            buf: BufReader::new(&whole[..len]),
        };
        let direct = NewNote::from_ww_bytes(&whole[..len]);
        let sent = bytes_of(&Among {
            flag: true,
            first: cut.clone(),
            nibble: Nibble::new(3).unwrap(),
            second: Some(cut.clone()),
            name: "after",
            last: cut,
        });
        let back = Among::<NewNote<'_>>::from_ww_bytes(&sent).unwrap();
        for copy in [&back.first, back.second.as_ref().unwrap(), &back.last] {
            let RefBox::Buf { buf } = copy else {
                panic!("a decoded RefBox is a Buf")
            };
            assert_eq!(buf.bytes_left(), len);
            assert_eq!(copy.read(), direct, "{len} bytes");
        }
        assert_eq!(
            (back.flag, back.nibble.value(), back.name),
            (true, 3, "after")
        );
        failed += usize::from(direct.is_err());
    }
    assert!(failed > 0, "some cut has to be malformed");
}

#[test]
fn a_box_made_by_hand_inside_a_byte_is_an_error() {
    let bytes = [0x12, 0x34, 0x56];
    let write = |buf: BufReader<'_>| {
        let value = RefBox::<u8>::Buf { buf };
        let owned = value.to_ww_bytes_owned();
        let borrowed = value.to_ww_bytes(&mut [0u8; 8]).map(|b| b.to_vec());
        assert_eq!(owned, borrowed);
        owned
    };
    let mut rd = BufReader::new(&bytes);
    rd.read_bool().unwrap();
    assert_eq!(write(rd), Err(Error::InvalidBitCount));
    let mut rd = BufReader::new(&bytes);
    rd.read_nib().unwrap();
    assert_eq!(write(rd), Err(Error::InvalidBitCount));
    // a length was read from the last byte, which is shared
    let mut rd = BufReader::new(&bytes);
    rd.read_rev_len().unwrap();
    assert_eq!(write(rd), Err(Error::InvalidBitCount));

    let mut rd = BufReader::new(&bytes);
    rd.read_u8().unwrap();
    assert_eq!(write(rd), Ok(vec![0x34, 0x56]));
    // an error the reader keeps is not lost
    let mut rd = BufReader::new(&[]);
    rd.read_u8_latch();
    assert_eq!(write(rd), Err(Error::OutOfBoundsReadU8));
}
