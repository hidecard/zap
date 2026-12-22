# sqlite-crud sample

Run: `zap run examples/sqlite-crud/main.zp` — parameterized CRUD specs + DTO.
Native side: `zap database plan examples/sqlite-crud` reads `[database]`
sqlite manifest. Limitation: request-time repository execution is adapter-owned;
sample does not execute SQL from Zap code.
