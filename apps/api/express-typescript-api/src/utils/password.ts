import { hash as bcryptHash, hashSync as bcryptHashSync, verify as bcryptVerify } from '@node-rs/bcrypt';
import { verify as verifyArgon2 } from '@node-rs/argon2';

/**
 * Passwords are stored as bcrypt, like the Go and Java backends. The Rust,
 * .NET, Flask and Laravel backends write Argon2id into the same users table,
 * so those hashes are verified too and an account works on every backend.
 */

// Native bcrypt that runs on the libuv thread pool. A pure-JS bcrypt at this
// cost blocks the event loop for a few hundred milliseconds per login.
const BCRYPT_COST = 12;

/**
 * The parameters of a stored Argon2id hash. They are bounded far above what
 * any RefURL backend writes, so a tampered row cannot make one login use
 * gigabytes of memory or minutes of CPU.
 */
const ARGON2ID = /^\$argon2id\$v=19\$m=(\d{1,7}),t=(\d{1,3}),p=(\d{1,3})\$[^$]+\$[^$]+$/;
const MAX_MEMORY_KIB = 256 * 1024;
const MAX_ITERATIONS = 10;
const MAX_PARALLELISM = 16;

export function hashPassword(password: string): Promise<string> {
  return bcryptHash(password, { cost: BCRYPT_COST });
}

export function hashPasswordSync(password: string): string {
  return bcryptHashSync(password, { cost: BCRYPT_COST });
}

/** Checks a password against a bcrypt or an Argon2id hash. */
export async function verifyPassword(
  password: string,
  stored: string | null | undefined,
): Promise<boolean> {
  if (typeof stored !== 'string' || stored === '') {
    return false;
  }
  if (stored.startsWith('$argon2')) {
    if (!argon2WithinBounds(stored)) {
      return false;
    }
    try {
      return await verifyArgon2(stored, password);
    } catch {
      return false;
    }
  }
  try {
    return await bcryptVerify(password, stored);
  } catch {
    return false;
  }
}

function argon2WithinBounds(stored: string): boolean {
  const match = ARGON2ID.exec(stored);
  if (!match) {
    return false;
  }
  const [memory, iterations, parallelism] = match.slice(1, 4).map(Number);
  return (
    memory > 0 &&
    memory <= MAX_MEMORY_KIB &&
    iterations > 0 &&
    iterations <= MAX_ITERATIONS &&
    parallelism > 0 &&
    parallelism <= MAX_PARALLELISM
  );
}
