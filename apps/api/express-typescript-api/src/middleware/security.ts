import rateLimit from 'express-rate-limit';
import hpp from 'hpp';
import compression from 'compression';
import { Request, Response } from 'express';
import { env } from '../config/env';

// Rate limiting, per client IP. The counters live in memory, so each process
// counts on its own; run a shared limiter in front when you scale out.
const tooManyRequests = {
  success: false,
  message: 'Too many requests, please try again later',
  error: {
    message: 'Too many requests, please try again later',
    code: 'too_many_requests',
  },
};

export const createRateLimiter = (limit: number) =>
  rateLimit({
    windowMs: 60 * 1000,
    limit,
    message: tooManyRequests,
    standardHeaders: true,
    legacyHeaders: false,
    skip: () => !env.RATE_LIMIT_ENABLED,
  });

/** Every request. */
export const limiter = createRateLimiter(env.RATE_LIMIT_PER_MINUTE);

/** /auth/*, on top of the general budget, to slow password guessing. */
export const authLimiter = createRateLimiter(env.RATE_LIMIT_AUTH_PER_MINUTE);

// Compression middleware
export const compressionMiddleware = compression({
  filter: (req: Request, res: Response) => {
    if (req.headers['x-no-compression']) {
      return false;
    }
    return compression.filter(req, res);
  },
});

// Security headers middleware
export const securityHeaders = (
  req: Request,
  res: Response,
  next: Function
) => {
  // Prevent clickjacking
  res.setHeader('X-Frame-Options', 'DENY');

  // Enable XSS protection in browsers
  res.setHeader('X-XSS-Protection', '1; mode=block');

  // Prevent MIME type sniffing
  res.setHeader('X-Content-Type-Options', 'nosniff');

  // Strict Transport Security
  res.setHeader(
    'Strict-Transport-Security',
    'max-age=31536000; includeSubDomains'
  );

  // Content Security Policy
  res.setHeader(
    'Content-Security-Policy',
    "default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval'; style-src 'self' 'unsafe-inline';"
  );

  // Referrer Policy
  res.setHeader('Referrer-Policy', 'strict-origin-when-cross-origin');

  // Permissions Policy
  res.setHeader(
    'Permissions-Policy',
    'camera=(), microphone=(), geolocation=(), interest-cohort=()'
  );

  next();
};

// HTTP Parameter Pollution protection
export const hppMiddleware = hpp({
  whitelist: [
    'filter',
    'sort',
    'page',
    'limit',
    'fields',
    'select',
    'populate',
  ],
});
