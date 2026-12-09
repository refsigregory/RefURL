import { z } from 'zod';

/** The development fallback for JWT_SECRET. A production process refuses it. */
export const DEV_JWT_SECRET = 'dev-only-secret-change-me-dev-only-secret-change-me';

const envSchema = z.object({
  NODE_ENV: z.enum(['development', 'production', 'test']).default('development'),
  PORT: z.string().transform(Number).default('3000'),
  LOG_LEVEL: z.enum(['error', 'warn', 'info', 'debug']).default('info'),
  API_PREFIX: z.string().default('/api'),
  
  // Database
  DATABASE_URL: z.string().optional(),
  DB_DRIVER: z.enum(['postgres', 'mysql', 'sqlite']).default('postgres'),
  DB_HOST: z.string().default('localhost'),
  DB_PORT: z.string().transform(Number).default('5432'),
  DB_NAME: z.string().default('refurl'),
  DB_USER: z.string().default('postgres'),
  DB_PASSWORD: z.string().default('password'),
  DB_SSL_MODE: z.enum(['disable', 'require', 'verify-ca', 'verify-full']).default('disable'),
  
  // JWT
  // Required in production, and at least 32 bytes there: openssl rand -base64 48
  JWT_SECRET: z.string().default(DEV_JWT_SECRET),
  JWT_EXPIRES_IN: z.string().default('24h'),
  
  // CORS: comma-separated origins. A wildcard is refused in production.
  CORS_ALLOWED_ORIGINS: z
    .string()
    .default('http://localhost:5173,http://localhost:3000')
    .transform((value) =>
      value
        .split(',')
        .map((origin) => origin.trim())
        .filter(Boolean),
    ),

  // Largest accepted request body, in bytes.
  MAX_BODY_BYTES: z.string().default('65536').transform(Number).pipe(z.number().int().positive()),

  // Rate limiting, per client IP
  RATE_LIMIT_ENABLED: z
    .enum(['true', 'false'])
    .default('true')
    .transform((value) => value === 'true'),
  RATE_LIMIT_PER_MINUTE: z.string().default('120').transform(Number).pipe(z.number().int().positive()),
  RATE_LIMIT_AUTH_PER_MINUTE: z.string().default('10').transform(Number).pipe(z.number().int().positive()),
  // Read the client IP from X-Forwarded-For. Only behind a proxy that
  // overwrites that header: otherwise any client picks its own address.
  TRUST_PROXY: z
    .enum(['true', 'false'])
    .default('false')
    .transform((value) => value === 'true'),

  // Email
  SMTP_HOST: z.string().optional(),
  SMTP_PORT: z.string().transform(Number).optional(),
  SMTP_USER: z.string().optional(),
  SMTP_PASS: z.string().optional(),

  // Initial setup
  INITIAL_USER_PASSWORD: z.string().default('admin123'),
});

export type EnvConfig = z.infer<typeof envSchema>;

/** Refuses to start a production process on development defaults. */
const checkProduction = (config: EnvConfig): void => {
  if (config.NODE_ENV !== 'production') {
    return;
  }
  if (config.JWT_SECRET === DEV_JWT_SECRET || Buffer.byteLength(config.JWT_SECRET) < 32) {
    throw new Error('JWT_SECRET must be set to at least 32 bytes in production');
  }
  if (config.CORS_ALLOWED_ORIGINS.includes('*')) {
    throw new Error('CORS_ALLOWED_ORIGINS must not be * in production');
  }
};

export const validateEnv = (): EnvConfig => {
  try {
    const config = envSchema.parse(process.env);
    checkProduction(config);
    return config;
  } catch (error) {
    console.error('Invalid configuration:', error instanceof Error ? error.message : error);
    process.exit(1);
  }
};

export const env = validateEnv(); 