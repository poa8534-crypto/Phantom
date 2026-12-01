# openssl

**What it does:** Inspects keys, certificates and does standard crypto operations from the command line.

**Use it when:** a crypto challenge gives you an RSA key, certificate or encrypted file, or you need to compute a hash or decode base64.

**Skip it when:** the challenge needs custom maths on big numbers (use Python with `gmpy2` or `sympy`).

**Commands:**
- `openssl rsa -pubin -in key.pem -text -noout` (modulus and exponent of a public key)
- `openssl x509 -in cert.pem -text -noout` (certificate details)
- `openssl dgst -sha256 FILE`
- `openssl enc -d -aes-256-cbc -in FILE -k PASSWORD -pbkdf2` (decrypt)
- `openssl base64 -d -in FILE`

**Reading the output:** A small RSA modulus (under about 512 bits), a tiny exponent such as 3, or two keys sharing a factor are classic weaknesses. In a certificate check the subject, the validity dates and the alternative names.

**Pitfalls:** Decrypt needs the exact cipher, digest and `-pbkdf2` setting used to encrypt. Wrong options give garbage or `bad decrypt` rather than a clear error. Do not run `openssl s_client` against hosts you are not scoped for.

**Next:** Weak RSA: factor the modulus with `py:sympy` or look it up in a factor database. Decrypted data: `file`.
