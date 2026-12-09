import { hashSync } from '@node-rs/bcrypt';
import { verifyPassword } from '../../utils/password';

// Written by argon2-cffi (the Flask backend) with m=19456, t=2, p=1.
const ARGON2ID =
  '$argon2id$v=19$m=19456,t=2,p=1$ex1ORx/HRDr2Yt1mD9VhxA$lko0unEQFcYn4s8ZE9Ood2taUP5wapDFg2BjMG6wexc';
const PASSWORD = 'Corr3ct-Horse-Battery!';

describe('verifyPassword', () => {
  it('verifies bcrypt', async () => {
    const stored = hashSync(PASSWORD, { cost: 4 });
    await expect(verifyPassword(PASSWORD, stored)).resolves.toBe(true);
    await expect(verifyPassword('wrong-password-123', stored)).resolves.toBe(false);
  });

  it('verifies $2b$ bcrypt written by other backends', async () => {
    // Written by the Python bcrypt library at cost 4.
    const stored = '$2b$04$5JRePI4Cydj9sS4Lr4ZfWOdJU7/JXak7KDSUFoHs.APYDJwNQsgIm';
    await expect(verifyPassword(PASSWORD, stored)).resolves.toBe(true);
  });

  it('verifies Argon2id written by other backends', async () => {
    await expect(verifyPassword(PASSWORD, ARGON2ID)).resolves.toBe(true);
    await expect(verifyPassword('wrong-password-123', ARGON2ID)).resolves.toBe(false);
  });

  it('refuses Argon2id with oversized or malformed parameters', async () => {
    for (const stored of [
      ARGON2ID.replace('m=19456', 'm=9999999'),
      ARGON2ID.replace('t=2', 't=99'),
      '$argon2id$v=19$m=19456,t=2,p=1$onlysalt',
    ]) {
      await expect(verifyPassword(PASSWORD, stored)).resolves.toBe(false);
    }
  });
});
