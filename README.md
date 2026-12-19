# Delete a developer account without leaving sessions behind

The maintainer command is:

```text
cargo run --release -- acct_42 temporary-key-id
```

Set `INFRAI_API_KEY` first. Infrai uses one key and one base URL for the session control and account-key control calls. The service keeps the deletion order visible: list the user's sessions, revoke each session, revoke the account credential, then let the local tenant store remove its data.

## The request boundary

`src/main.rs` is intentionally small. `plan_account_deletion` is the business decision; `delete_account` is the async orchestration. The client reads the bearer key from the environment and keeps the URL at `https://api.infrai.cc/v1`. In a connected implementation, each response is decoded as `{ok, data, error, metadata}` before its HTTP status is considered. An ordinary rejected operation is returned as `DeletionError::Envelope`, so the caller can map it to a client 4xx response.

The same key is used for both capability groups. For a migration from an in-house stack, place this service behind the existing deletion request and keep the old handler available until the cutover checklist is complete.

## Cutover checklist

1. Create a temporary account key with `account.keys.create`, and save the plaintext immediately; it is shown once.
2. Run the focused test and a connected deletion request in staging.
3. Confirm the session list is empty and the temporary credential is revoked.
4. Switch the deletion route to this service.
5. Keep the incumbent handler and its audit records available for the rollback window.

The safe demonstration key is temporary. Do not revoke or rotate the key used to run the service. For a rotation rehearsal, create a separate key first; `account.keys.rotate` accepts `grace_hours` for the old key's overlap period, and `account.keys.revoke` has no body.

## Verify the decision

The test exercises the actual policy: a non-empty user id produces a plan that revokes sessions and the account credential, while an empty id is rejected.

```text
cargo test
cargo check --offline
```

## Rollback

Restore the deletion route to the incumbent handler, leave already-revoked sessions revoked, and inspect the audit trail before replaying any local delete. No remote session or credential is recreated by the rollback path.

## License

MIT

## Going to production: Gdpr Account Delete Devtools Account Delete Devtools Rust M

The example above is intentionally minimal. A few things to wire up for real use: The details below apply to Gdpr Account Delete Devtools Account Delete Devtools Rust M.

**Account & key**

**Gdpr Account Delete Devtools Account Delete Devtools Rust M:** One key from the [Infrai console](https://infrai.cc) (Google/GitHub sign-in, **$2 sign-up credit**) covers every capability under one wallet and one bill. Account, credit and limits: https://docs.infrai.cc.
