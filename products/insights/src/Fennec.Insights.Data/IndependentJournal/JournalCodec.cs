using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

namespace Fennec.Insights.Data.IndependentJournal;

/// <summary>The formats a journal record can be stored in; the value is the record's first byte.
/// Both are always readable. Records are write-once, so a format can never be retired while a
/// journal written in it is retained.</summary>
public enum JournalRecordFormat : byte
{
    /// <summary>Written by every build before the change of identity, and the only format they read.</summary>
    ApexRacers = 1,

    /// <summary>The same layout and blob names, bound to the Fennec Insights identity.</summary>
    Fennec = 2,
}

/// <summary>Turns identifiers into keyed-hash blob names and records into authenticated
/// ciphertext. A payload is bound to the name it was written under, so a record moved to another
/// name fails authentication instead of reading as a different fact.</summary>
internal sealed class JournalCodec
{
    private const int NonceBytes = 12;
    private const int TagBytes = 16;
    private readonly byte[] naming;
    private readonly byte[] sealing;

    public JournalCodec(byte[] naming, byte[] sealing)
    {
        if (naming.Length != 32 || sealing.Length != 32 || naming.AsSpan().SequenceEqual(sealing))
            throw new ArgumentException("The naming and sealing materials must be two different 32-byte values.");
        this.naming = [.. naming];
        this.sealing = [.. sealing];
    }

    public string NamingFingerprint(JournalRecordFormat format) => Fingerprint(format, "naming", naming);
    public string SealingFingerprint(JournalRecordFormat format) => Fingerprint(format, "sealing", sealing);

    /// <summary>A stable, non-reversible name segment for one identifier in one domain. It is the same
    /// in every format, so a retried operation always finds the record it already has.</summary>
    public string Segment(string domain, string value) =>
        Convert.ToHexStringLower(HMACSHA256.HashData(naming, Encoding.UTF8.GetBytes($"{domain}:{value}")));

    public byte[] Seal<T>(JournalRecordFormat format, string name, T record)
    {
        var plaintext = JsonSerializer.SerializeToUtf8Bytes(record);
        var output = new byte[1 + NonceBytes + TagBytes + plaintext.Length];
        output[0] = (byte)format;
        var nonce = output.AsSpan(1, NonceBytes);
        RandomNumberGenerator.Fill(nonce);
        using var aes = new AesGcm(sealing, TagBytes);
        aes.Encrypt(nonce, plaintext, output.AsSpan(1 + NonceBytes + TagBytes), output.AsSpan(1 + NonceBytes, TagBytes),
            AssociatedData(format, name));
        return output;
    }

    /// <summary>Opens a record in either format. Throws <see cref="CryptographicException"/> for a
    /// tampered, moved, relabelled or foreign record.</summary>
    public T Open<T>(string name, ReadOnlySpan<byte> sealedRecord)
    {
        if (sealedRecord.Length < 1 + NonceBytes + TagBytes)
            throw new CryptographicException("Unrecognized journal record format.");
        var plaintext = new byte[sealedRecord.Length - 1 - NonceBytes - TagBytes];
        using var aes = new AesGcm(sealing, TagBytes);
        aes.Decrypt(sealedRecord.Slice(1, NonceBytes), sealedRecord[(1 + NonceBytes + TagBytes)..],
            sealedRecord.Slice(1 + NonceBytes, TagBytes), plaintext, AssociatedData((JournalRecordFormat)sealedRecord[0], name));
        return JsonSerializer.Deserialize<T>(plaintext) ?? throw new CryptographicException("Empty journal record.");
    }

    // The identities below are part of stored, write-once records. They name the format, not the
    // product's current brand: never rename them.
    private static (string RecordPrefix, string FingerprintPrefix) Identity(JournalRecordFormat format) => format switch
    {
        JournalRecordFormat.ApexRacers => ("", "apexracers-journal"),
        JournalRecordFormat.Fennec => ("fennec-insights-journal:v2:", "fennec-insights-journal"),
        _ => throw new CryptographicException("Unrecognized journal record format."),
    };

    private static byte[] AssociatedData(JournalRecordFormat format, string name) =>
        Encoding.UTF8.GetBytes(Identity(format).RecordPrefix + name);

    private static string Fingerprint(JournalRecordFormat format, string purpose, byte[] material) =>
        Convert.ToHexStringLower(SHA256.HashData([.. Encoding.UTF8.GetBytes($"{Identity(format).FingerprintPrefix}-{purpose}:"), .. material]));
}
