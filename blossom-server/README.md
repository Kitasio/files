# Blossom Protocol Server

A Rust implementation of the [Blossom Protocol](https://github.com/hzrd149/blossom) - a decentralized blob storage server using Nostr for authentication.

## Features

✅ **BUD-01: Blob Retrieval**
- GET /:hash - Retrieve blobs by SHA256 hash
- HEAD /:hash - Get blob metadata
- File extension support (.pdf, .png, etc.)
- CORS headers on all responses
- Range request headers (Accept-Ranges)
- X-Reason headers on errors

✅ **BUD-02: Blob Management**
- ✅ PUT /upload - Upload blobs with Nostr authorization
- ✅ DELETE /:hash - Delete blobs with Nostr authorization
- ✅ GET /list/:pubkey - List blobs by pubkey
- ✅ Blob descriptors (JSON response format)
- ✅ SHA256 verification (server never modifies blobs)
- ✅ MIME type detection
- ✅ Authorization validation (verb, expiration, x tags)

✅ **BUD-06: Upload Requirements**
- ✅ HEAD /upload - Pre-flight upload validation
- ✅ Support for X-SHA-256, X-Content-Length, X-Content-Type headers
- ✅ File size validation before upload
- ✅ Authorization validation before upload
- ✅ Proper error responses with X-Reason headers

## License

MIT

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes with tests
4. Ensure all tests pass: `cargo test`
5. Submit a pull request

## Resources

- [Blossom Protocol Specification](https://github.com/hzrd149/blossom)
- [Nostr Protocol (NIPs)](https://github.com/nostr-protocol/nips)
- [NIP-07: Browser Extension](https://github.com/nostr-protocol/nips/blob/master/07.md)
- [NIP-40: Expiration Timestamp](https://github.com/nostr-protocol/nips/blob/master/40.md)
