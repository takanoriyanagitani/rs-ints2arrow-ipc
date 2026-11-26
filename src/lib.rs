use std::io;
use std::sync::Arc;

use io::BufWriter;
use io::Write;

use io::Read;

use arrow_schema::DataType;
use arrow_schema::Field;
use arrow_schema::Schema;
use arrow_schema::SchemaRef;

use arrow_data::ArrayData;

use arrow_array::RecordBatch;

use arrow_array::Array;
use arrow_array::ArrayRef;

use arrow_array::Int32Array;

use arrow_ipc::writer::IpcWriteOptions;
use arrow_ipc::writer::StreamWriter;

use arrow_ipc::CompressionType;

use arrow_buffer::Buffer;
use arrow_buffer::ScalarBuffer;

pub fn rbat2ints(rbat: RecordBatch) -> Result<Int32Array, io::Error> {
    let (_, v, _) = rbat.into_parts();
    let varef: Vec<ArrayRef> = v;
    let oaref: Option<ArrayRef> = varef.into_iter().next();
    let Some(aref) = oaref else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "empty batch got",
        ));
    };

    let dat: ArrayData = aref.into_data();
    Ok(dat.into())
}

pub fn ints2rbat(ints: Int32Array, sch: SchemaRef) -> Result<RecordBatch, io::Error> {
    let va: Vec<ArrayRef> = vec![Arc::new(ints)];
    RecordBatch::try_new(sch, va).map_err(io::Error::other)
}

pub fn sbuf2ints(sbuf: ScalarBuffer<i32>) -> Int32Array {
    Int32Array::new(sbuf, None)
}

pub fn buf2sbuf(buf: Buffer) -> ScalarBuffer<i32> {
    buf.into()
}

pub fn ints2sbuf(ints: Int32Array) -> ScalarBuffer<i32> {
    let (_, sbuf, _) = ints.into_parts();
    sbuf
}

pub fn sbuf2buf(sbuf: ScalarBuffer<i32>) -> Buffer {
    sbuf.into()
}

pub fn buf2bytes(buf: Buffer) -> Result<Vec<u8>, io::Error> {
    buf.into_vec()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid layout"))
}

pub fn bytes2buf(bytes: Vec<u8>) -> Buffer {
    let offset: usize = bytes.as_ptr().align_offset(std::mem::align_of::<i32>());
    let is_aligned: bool = 0 == offset;
    match is_aligned {
        true => Buffer::from_vec(bytes),
        false => Buffer::from_slice_ref(&bytes),
    }
}

pub fn rdr2bat2sink<R, S>(
    mut rdr: R,
    icount: u16,
    mut sink: S,
    sch: SchemaRef,
) -> Result<(), io::Error>
where
    R: Read,
    S: FnMut(&RecordBatch) -> Result<(), io::Error>,
{
    let cap: usize = usize::from(icount) * 4;
    let limit: u64 = u64::from(icount) * 4;

    let buf: Vec<u8> = Vec::with_capacity(cap);
    let mut obuf: Option<Vec<u8>> = Some(buf);
    let rref: &mut R = &mut rdr;
    loop {
        let mut taken = rref.take(limit);
        let obuf4loop: Option<Vec<u8>> = obuf.take();
        let Some(buf4loop) = obuf4loop else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "the buffer gone"));
        };

        let mut b4l: Vec<u8> = buf4loop;
        b4l.clear();
        let sz: usize = taken.read_to_end(&mut b4l)?;
        if 0 == sz {
            return Ok(());
        }
        b4l.truncate(sz);
        let mod4: usize = sz % 4;
        if 0 != mod4 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid data length",
            ));
        }
        let buffer: Buffer = bytes2buf(b4l);
        let sbuf: ScalarBuffer<i32> = buf2sbuf(buffer);
        let iarr: Int32Array = sbuf2ints(sbuf);
        let rbat: RecordBatch = ints2rbat(iarr, sch.clone())?;
        sink(&rbat)?;
        let iarr: Int32Array = rbat2ints(rbat)?;
        let sbuf: ScalarBuffer<_> = ints2sbuf(iarr);
        let buffer: Buffer = sbuf2buf(sbuf);
        let bytes: Vec<u8> = buf2bytes(buffer)?;
        obuf.replace(bytes);
    }
}

pub fn rdr2bat2wtr<R, W>(
    rdr: R,
    wtr: W,
    icount: u16,
    sch: SchemaRef,
    opts: Option<IpcWriteOptions>,
) -> Result<(), io::Error>
where
    R: Read,
    W: Write,
{
    let mut swtr: StreamWriter<W> = match opts {
        None => StreamWriter::try_new(wtr, &sch),
        Some(iwo) => StreamWriter::try_new_with_options(wtr, &sch, iwo),
    }
    .map_err(io::Error::other)?;
    rdr2bat2sink(
        rdr,
        icount,
        |rbat: &RecordBatch| swtr.write(rbat).map_err(io::Error::other),
        sch,
    )?;
    let mut w: W = swtr.into_inner().map_err(io::Error::other)?;
    w.flush()
}

pub fn colname2field(colname: &str, nullable: bool) -> Field {
    Field::new(colname, DataType::Int32, nullable)
}

pub fn colname2schema(colname: &str, nullable: bool) -> Schema {
    let f: Field = colname2field(colname, nullable);
    Schema::new(vec![f])
}

pub fn ctyp2iopts(octyp: Option<CompressionType>) -> Option<IpcWriteOptions> {
    IpcWriteOptions::default().try_with_compression(octyp).ok()
}

pub const COLUMN_NAME_DEFAULT: &str = "integers";
pub const INTS_PER_BAT_DEFAULT: u16 = 8192;
pub const ENABLE_LZ4_DEFAULT: bool = false;
pub const NULLABLE_DEFAULT: bool = false;

pub struct SimpleConfig {
    pub column_name: String,
    pub ints_per_bat: u16,
    pub enable_lz4: bool,
    pub nullable: bool,
}

impl Default for SimpleConfig {
    fn default() -> Self {
        Self {
            column_name: COLUMN_NAME_DEFAULT.into(),
            ints_per_bat: INTS_PER_BAT_DEFAULT,
            enable_lz4: ENABLE_LZ4_DEFAULT,
            nullable: NULLABLE_DEFAULT,
        }
    }
}

impl SimpleConfig {
    pub fn with_ints_per_bat(mut self, neo: u16) -> Self {
        self.ints_per_bat = neo;
        self
    }
}

impl SimpleConfig {
    pub fn with_enable_lz4(mut self, neo: bool) -> Self {
        self.enable_lz4 = neo;
        self
    }
}

impl SimpleConfig {
    pub fn to_wopts(&self) -> Option<IpcWriteOptions> {
        let octyp = match self.enable_lz4 {
            false => None,
            true => Some(CompressionType::LZ4_FRAME),
        };
        ctyp2iopts(octyp)
    }
}

impl SimpleConfig {
    pub fn to_sch(&self) -> Schema {
        colname2schema(&self.column_name, self.nullable)
    }
}

impl SimpleConfig {
    pub fn rdr2ints2rbat2ipc2wtr<R, W>(&self, rdr: R, wtr: W) -> Result<(), io::Error>
    where
        R: Read,
        W: Write,
    {
        let icount: u16 = self.ints_per_bat;
        let opts: Option<IpcWriteOptions> = self.to_wopts();
        let sref: SchemaRef = self.to_sch().into();
        rdr2bat2wtr(rdr, wtr, icount, sref, opts)
    }
}

impl SimpleConfig {
    pub fn stdin2ints2ipc2stdout(&self) -> Result<(), io::Error> {
        let o = io::stdout();
        let mut ol = o.lock();
        self.rdr2ints2rbat2ipc2wtr(io::stdin().lock(), BufWriter::new(&mut ol))?;
        ol.flush()
    }
}
