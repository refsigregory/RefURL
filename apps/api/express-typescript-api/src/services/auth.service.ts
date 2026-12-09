import jwt, { SignOptions } from 'jsonwebtoken';
import { UniqueConstraintError } from 'sequelize';
import { ConflictError, UnauthorizedError } from '../types/errors';
import { env } from '../config/env';
import logger from '../utils/logger';
import User, { UserAttributes } from '../models/user.model';
import { hashPassword, hashPasswordSync, verifyPassword } from '../utils/password';

export interface RegisterData {
  email: string;
  password: string;
  name: string;
}

export interface LoginData {
  email: string;
  password: string;
}

/** Compared against when the email is unknown, so both failures take as long. */
const DECOY_HASH = hashPasswordSync('decoy-password-for-timing');

const INVALID_CREDENTIALS = 'Invalid email or password';

export class AuthService {
  async register(data: RegisterData) {
    const hashedPassword = await hashPassword(data.password);

    let user: User;
    try {
      // The unique index on email decides, so two concurrent sign-ups for one
      // address cannot both succeed.
      user = await User.create({
        email: data.email,
        name: data.name,
        password: hashedPassword,
      } as UserAttributes);
    } catch (error) {
      if (error instanceof UniqueConstraintError) {
        throw new ConflictError('An account with this email already exists');
      }
      throw error;
    }

    logger.info(`User registered: ${user.id}`);
    return this.authResult(user);
  }

  async login(data: LoginData) {
    const user = await User.findOne({ where: { email: data.email } });
    if (!user) {
      await verifyPassword(data.password, DECOY_HASH);
      throw new UnauthorizedError(INVALID_CREDENTIALS);
    }

    const isValidPassword = await verifyPassword(data.password, user.password);
    if (!isValidPassword) {
      throw new UnauthorizedError(INVALID_CREDENTIALS);
    }

    return this.authResult(user);
  }

  private authResult(user: User) {
    return {
      user: {
        id: Number(user.id),
        email: user.email,
        name: user.name,
      },
      token: this.generateToken(String(user.id)),
    };
  }

  private generateToken(userId: string): string {
    const options: SignOptions = {
      algorithm: 'HS256',
      expiresIn: env.JWT_EXPIRES_IN as SignOptions['expiresIn'],
    };

    return jwt.sign({ userId }, env.JWT_SECRET, options);
  }
}

export const authService = new AuthService();
