use tokio::io::AsyncReadExt;

pub async fn read_exact(
    read: &mut (impl AsyncReadExt + Unpin),
    buf: &mut [u8],
) -> std::io::Result<()> {
    let _ = read.read_exact(buf).await?;
    Ok(())
}

pub async fn read_u8(read: &mut (impl AsyncReadExt + Unpin)) -> std::io::Result<u8> {
    let mut b = [0u8; 1];
    read_exact(read, &mut b).await?;
    Ok(b[0])
}

pub async fn read_u16_be(read: &mut (impl AsyncReadExt + Unpin)) -> std::io::Result<u16> {
    let mut b = [0u8; 2];
    read_exact(read, &mut b).await?;
    Ok(u16::from_be_bytes(b))
}

pub async fn read_i16_be(read: &mut (impl AsyncReadExt + Unpin)) -> std::io::Result<i16> {
    Ok(read_u16_be(read).await? as i16)
}

pub async fn read_i32_be(read: &mut (impl AsyncReadExt + Unpin)) -> std::io::Result<i32> {
    let mut b = [0u8; 4];
    read_exact(read, &mut b).await?;
    Ok(i32::from_be_bytes(b))
}

pub async fn read_u24_be(read: &mut (impl AsyncReadExt + Unpin)) -> std::io::Result<u32> {
    let mut b = [0u8; 3];
    read_exact(read, &mut b).await?;
    Ok(((b[0] as u32) << 16) | ((b[1] as u32) << 8) | (b[2] as u32))
}
