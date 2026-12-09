import { Response, NextFunction } from 'express';
import jwt from 'jsonwebtoken';
import { env } from '../config/env';
import { UnauthorizedError } from '../types/errors';
import User from '../models/user.model';
import { Request } from '../types/express';

/** Verifies a bearer token and returns the id of an existing user. */
const resolveUser = async (authHeader: string): Promise<number> => {
  const [scheme, token] = authHeader.split(' ');
  if (scheme?.toLowerCase() !== 'bearer' || !token) {
    throw new UnauthorizedError('Authentication required');
  }

  let decoded: { userId?: string | number };
  try {
    decoded = jwt.verify(token, env.JWT_SECRET, { algorithms: ['HS256'] }) as {
      userId?: string | number;
    };
  } catch {
    throw new UnauthorizedError('Invalid or expired token');
  }

  const user = await User.findByPk(Number(decoded.userId));
  if (!user) {
    throw new UnauthorizedError('Invalid or expired token');
  }
  return Number(user.id);
};

/** Rejects a request without a valid bearer token with 401. */
export const authenticate = async (
  req: Request,
  res: Response,
  next: NextFunction
) => {
  try {
    req.user = { userId: await resolveUser(req.headers.authorization ?? '') };
    next();
  } catch (error) {
    next(error);
  }
};

/**
 * Attaches the user when a token is sent and lets the request through
 * anonymously otherwise. A token that is sent but invalid is still rejected,
 * so a client never silently loses its identity.
 */
export const optionalAuthenticate = async (
  req: Request,
  res: Response,
  next: NextFunction
) => {
  if (!req.headers.authorization) {
    next();
    return;
  }
  await authenticate(req, res, next);
};
